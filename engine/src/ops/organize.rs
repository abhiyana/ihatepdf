use lopdf::{Dictionary, Document, Object};

// --- FEATURE: ORGANIZE ---

pub fn apply_organize(doc: &mut Document, params: &serde_json::Value) -> Result<(), String> {
    let page_order: Vec<u32> = params
        .get("page_order")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .ok_or("Missing 'page_order' parameter".to_string())?;

    // Get current pages
    let pages = doc.get_pages();
    let mut new_page_ids = Vec::new();

    // 1. Map requested page numbers (1-based) to existing Object IDs
    for &page_num in &page_order {
        let object_id = pages
            .get(&page_num)
            .ok_or(format!("Page {} not found", page_num))?;
        new_page_ids.push(*object_id);
    }

    // 2. Create the new Pages Root Dictionary
    // PDF structure: Type = Pages, Count = X, Kids = [ID1, ID2...]
    let pages_dict = Dictionary::from_iter(vec![
        (b"Type".to_vec(), Object::Name(b"Pages".to_vec())),
        (b"Count".to_vec(), Object::Integer(page_order.len() as i64)),
        (
            b"Kids".to_vec(),
            Object::Array(new_page_ids.iter().map(|&id| Object::Reference(id)).collect()),
        ),
    ]);

    // 3. Add this new Pages root to the document (generating a safe new ID)
    let pages_root_id = doc.add_object(Object::Dictionary(pages_dict));

    // 4. Update the Catalog to point to this new Pages root
    // We need to find the Catalog ID first. Usually it's in the Trailer.
    // If we can't find it, we might create a new one, but for now let's assume standard PDF structure.
    
    // Update Trailer "Root" to point to our NEW Catalog if we made one, 
    // OR just update the existing Catalog to point to our NEW Pages root.
    // Let's try to update the existing Catalog first.
    
    // In lopdf, doc.catalog() gives us the dictionary, but we want the ID to update it?
    // Actually, simpler: Let's just create a NEW Catalog pointing to our NEW Pages root.
    // And update the Trailer to point to this NEW Catalog.
    
    let catalog_dict = Dictionary::from_iter(vec![
        (b"Type".to_vec(), Object::Name(b"Catalog".to_vec())),
        (b"Pages".to_vec(), Object::Reference(pages_root_id)),
    ]);

    let catalog_id = doc.add_object(Object::Dictionary(catalog_dict));
    doc.trailer.set("Root", catalog_id);

    // 5. CRITICAL: Update the "Parent" field of every Page object we are keeping.
    // They currently point to the OLD Pages root. They MUST point to the NEW Pages root.
    for &page_id in &new_page_ids {
         let page_obj = doc.get_object_mut(page_id)
            .map_err(|_| "Internal error: Page object missing during reorganize".to_string())?
            .as_dict_mut()
            .map_err(|_| "Internal error: Page is not a dictionary".to_string())?;
        
        page_obj.set(b"Parent", Object::Reference(pages_root_id));
    }
    
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::content::{Content, Operation};
    use lopdf::{Dictionary, Stream};

    fn create_minimal_pdf() -> Document {
        let mut doc = Document::with_version("1.7");
        let pages_id = doc.new_object_id();
        let font_id = doc.new_object_id();
        let content_id = doc.new_object_id();
        let page_id = doc.new_object_id();
        let catalog_id = doc.new_object_id();

        let content = Content {
            operations: vec![Operation::new("Td", vec![])],
        };

        doc.objects.insert(
            font_id,
            Object::Dictionary(Dictionary::from_iter(vec![
                (b"Type".to_vec(), "Font".into()),
                (b"Subtype".to_vec(), "Type1".into()),
                (b"BaseFont".to_vec(), "Courier".into()),
            ])),
        );

        doc.objects.insert(
            content_id,
            Object::Stream(Stream::new(Dictionary::new(), content.encode().unwrap())),
        );

        doc.objects.insert(
            page_id,
            Object::Dictionary(Dictionary::from_iter(vec![
                (b"Type".to_vec(), "Page".into()),
                (b"Parent".to_vec(), pages_id.into()),
                (
                    b"MediaBox".to_vec(),
                    vec![0.into(), 0.into(), 595.into(), 842.into()].into(),
                ),
                (b"Contents".to_vec(), content_id.into()),
                (
                    b"Resources".to_vec(),
                    Dictionary::from_iter(vec![(
                        b"Font".to_vec(),
                        Dictionary::from_iter(vec![(b"F1".to_vec(), font_id.into())]).into(),
                    )])
                    .into(),
                ),
            ])),
        );

        doc.objects.insert(
            pages_id,
            Object::Dictionary(Dictionary::from_iter(vec![
                (b"Type".to_vec(), "Pages".into()),
                (b"Kids".to_vec(), vec![page_id.into()].into()),
                (b"Count".to_vec(), 1.into()),
            ])),
        );

        doc.objects.insert(
            catalog_id,
            Object::Dictionary(Dictionary::from_iter(vec![
                (b"Type".to_vec(), "Catalog".into()),
                (b"Pages".to_vec(), pages_id.into()),
            ])),
        );

        doc.trailer.set("Root", catalog_id);

        doc
    }

    #[test]
    fn test_organize_preserves_content() {
        // 1. Create a minimal PDF
        let mut doc = create_minimal_pdf();
        
        // This minimal PDF has 1 page.
        // Let's verify initial state
        assert_eq!(doc.get_pages().len(), 1);
        
        // 2. Initial IDs
        let initial_pages = doc.get_pages();
        let initial_page_id = *initial_pages.get(&1).unwrap();
        
        // 3. Run Organize (re-order to just keep the same page, effectively a no-op but triggers logic)
        // Command: Keep page 1
        let params = serde_json::json!({
            "page_order": [1]
        });
        
        let result = apply_organize(&mut doc, &params);
        assert!(result.is_ok());
        
        // 4. Verify Structure
        let new_pages = doc.get_pages();
        assert_eq!(new_pages.len(), 1);
        
        let new_page_id = *new_pages.get(&1).unwrap();
        
        // The Page Object ID should remain the same!
        assert_eq!(initial_page_id, new_page_id);
        
        // 5. Verify Content Stream still exists
        let page_obj = doc.get_object(new_page_id).unwrap().as_dict().unwrap();
        let contents_ref = page_obj.get(b"Contents").unwrap().as_reference().unwrap();
        
        // This would panic or return None if the Content Stream was overwritten/lost
        assert!(doc.get_object(contents_ref).is_ok());
    }
}
