use lopdf::Document;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

// 1. Define the input structure
// JS will send: { "operation": "rotate", "params": { "angle": 90 } }
#[derive(Serialize, Deserialize)]
pub struct Command {
    pub operation: String,
    pub params: serde_json::Value,
}

// 2. Enable better error messages in the browser console
#[wasm_bindgen(start)]
pub fn main_js() -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    Ok(())
}

// 3. The Main Entry Point
#[wasm_bindgen]
pub fn process_pdf(file_bytes: &[u8], command_val: JsValue) -> Result<Vec<u8>, JsValue> {
    // Deserialize the command from JS
    let command: Command = serde_wasm_bindgen::from_value(command_val)?;

    web_sys::console::log_1(&JsValue::from_str(&format!(
        "Process PDF: Input size {} bytes",
        file_bytes.len()
    )));

    // Load the PDF from memory
    let mut doc = Document::load_mem(file_bytes)
        .map_err(|e| JsValue::from_str(&format!("Failed to load PDF: {}", e)))?;

    web_sys::console::log_1(&JsValue::from_str(&format!(
        "Process PDF: Loaded {} objects",
        doc.objects.len()
    )));

    // Debug logging
    let op = command.operation.as_str();
    web_sys::console::log_1(&JsValue::from_str(&format!(
        "Rust received operation: {}",
        op
    )));

    match op {
        "rotate" => unimplemented!(),
        "organize" => unimplemented!(),
        "delete" => unimplemented!(),
        "compress" => unimplemented!(),
        "protect" => unimplemented!(),
        "unlock" => unimplemented!(),
        _ => {
            return Err(JsValue::from_str(&format!(
                "Unknown operation: {}",
                command.operation
            )));
        }
    }

    // Save back to bytes
    // We strip time-stamps to keep the file deterministic and slightly smaller
    doc.version = "1.7".to_string();

    // CRITICAL FIX: Force CrossReferenceTable.
    // Default CrossReferenceStream can be problematic with Encryption or simple parsers.
    // This ensures a classic textual XRef table is written.
    doc.reference_table.cross_reference_type = lopdf::xref::XrefType::CrossReferenceTable;

    web_sys::console::log_1(&JsValue::from_str(&format!(
        "Pre-save object count: {}",
        doc.objects.len()
    )));

    let mut buffer = Vec::new();
    doc.save_to(&mut buffer)
        .map_err(|e| JsValue::from_str(&format!("Failed to save PDF: {}", e)))?;

    // Verify integrity immediately
    if let Ok(reloaded) = Document::load_mem(&buffer) {
        web_sys::console::log_1(&JsValue::from_str(&format!(
            "Verification: Reloaded PDF has {} objects",
            reloaded.objects.len()
        )));
        if reloaded.objects.len() <= 1 {
            web_sys::console::error_1(&JsValue::from_str(
                "CRITICAL: Saved PDF output appears corrupt (only 1 object)!",
            ));
        }
    } else {
        web_sys::console::error_1(&JsValue::from_str(
            "CRITICAL: Saved PDF output cannot be parsed!",
        ));
    }

    web_sys::console::log_1(&JsValue::from_str(&format!(
        "PDF Processed. Output size: {} bytes",
        buffer.len()
    )));

    Ok(buffer)
}