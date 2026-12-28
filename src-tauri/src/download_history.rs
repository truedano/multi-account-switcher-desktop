use crate::models::{DownloadItemStatus, DownloadRecord};

pub const MAX_RECORDS: usize = 50;

pub fn append_or_update(records: &[DownloadRecord], item: DownloadRecord) -> Vec<DownloadRecord> {
    let mut next = Vec::with_capacity((records.len() + 1).min(MAX_RECORDS));
    next.push(item);
    for existing in records {
        if existing.id != next[0].id {
            next.push(existing.clone());
        }
        if next.len() >= MAX_RECORDS {
            break;
        }
    }
    next
}

pub fn encode(records: &[DownloadRecord]) -> String {
    let capped: Vec<&DownloadRecord> = records.iter().take(MAX_RECORDS).collect();
    serde_json::to_string(&capped).unwrap_or_else(|_| "[]".to_string())
}

pub fn decode(raw_json: Option<&str>, interrupted_message: &str) -> Vec<DownloadRecord> {
    let Some(raw) = raw_json.map(str::trim).filter(|s| !s.is_empty()) else {
        return Vec::new();
    };
    let Ok(mut items) = serde_json::from_str::<Vec<DownloadRecord>>(raw) else {
        return Vec::new();
    };
    items.truncate(MAX_RECORDS);
    for item in &mut items {
        if item.status == DownloadItemStatus::InProgress {
            item.status = DownloadItemStatus::Failed;
            item.error_message = Some(interrupted_message.to_string());
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, status: DownloadItemStatus) -> DownloadRecord {
        DownloadRecord {
            id: id.to_string(),
            filename: format!("file-{id}.pdf"),
            status,
            bytes_downloaded: 1024,
            total_bytes: Some(2048),
            file_path: Some(format!("C:\\Downloads\\file-{id}.pdf")),
            mime_type: Some("application/pdf".to_string()),
            error_message: None,
            updated_at_millis: 1000,
        }
    }

    #[test]
    fn enforces_max_50_records_and_excludes_raw_url_field() {
        let mut records = Vec::new();
        for i in 0..60 {
            records = append_or_update(&records, record(&i.to_string(), DownloadItemStatus::Completed));
        }
        assert_eq!(records.len(), MAX_RECORDS);
        assert_eq!(records[0].id, "59");

        let encoded = encode(&records);
        assert!(!encoded.contains("\"url\""));
        assert!(!encoded.contains("sourceUrl"));
    }

    #[test]
    fn decode_marks_in_progress_items_as_interrupted_failed() {
        let encoded = encode(&[record("1", DownloadItemStatus::InProgress)]);
        let decoded = decode(Some(&encoded), "Interrupted (app closed)");
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].status, DownloadItemStatus::Failed);
        assert_eq!(decoded[0].error_message.as_deref(), Some("Interrupted (app closed)"));
    }
}
