//! Multipart primitives: create, upload part, complete, abort. Op counting: create/part/complete = Put (class A),
//! abort = Delete (class A).

use lilith_egress::Method;

use super::object::{ok_or, PutOptions};
use super::{errors, Call, R2Store};
use crate::{ObjectKey, Op, OpClass, Result, StorageError};

fn q(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

fn tag<'a>(body: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let start = body.find(&open)? + open.len();
    let len = body[start..].find(&format!("</{name}>"))?;
    Some(&body[start..start + len])
}

fn safe(v: &str, max: usize) -> bool {
    !v.is_empty()
        && v.len() <= max
        && v.bytes()
            .all(|b| b.is_ascii_graphic() && !b"<>&".contains(&b))
}

impl R2Store {
    /// Start a multipart upload; returns the upload id.
    pub async fn create_multipart(&self, key: &ObjectKey, o: &PutOptions) -> Result<String> {
        self.ops.record(Op::Put);
        let headers = self.put_headers(o)?;
        let c = Call {
            class: OpClass::A,
            method: Method::POST,
            key,
            query: q(&[("uploads", "")]),
            headers,
            body: None,
        };
        let resp = self.call(c).await?;
        ok_or(&resp, key)?;
        let body = String::from_utf8_lossy(&resp.body);
        let id = tag(&body, "UploadId").filter(|id| safe(id, 1024));
        id.map(str::to_string).ok_or(StorageError::Remote {
            status: resp.status,
            code: "NoUploadId".into(),
        })
    }

    /// Upload part `n` (1-based); returns its ETag.
    pub async fn upload_part(
        &self,
        key: &ObjectKey,
        id: &str,
        n: u32,
        bytes: &[u8],
    ) -> Result<String> {
        self.ops.record(Op::Put);
        let n = n.to_string();
        let query = q(&[("partNumber", &n), ("uploadId", id)]);
        let c = Call {
            class: OpClass::A,
            method: Method::PUT,
            key,
            query,
            headers: Vec::new(),
            body: Some(bytes.to_vec()),
        };
        let resp = self.call(c).await?;
        ok_or(&resp, key)?;
        let etag = resp.header("etag").filter(|e| safe(e, 128));
        etag.map(str::to_string).ok_or(StorageError::Remote {
            status: resp.status,
            code: "NoETag".into(),
        })
    }

    /// Complete with `(part number, etag)` in order. A 200 carrying `<Error>` is an error.
    pub async fn complete_multipart(
        &self,
        key: &ObjectKey,
        id: &str,
        parts: &[(u32, String)],
    ) -> Result<()> {
        self.ops.record(Op::Put);
        let mut xml = String::from("<CompleteMultipartUpload>");
        for (n, etag) in parts {
            let etag = etag.replace('"', "&quot;");
            xml.push_str(&format!(
                "<Part><PartNumber>{n}</PartNumber><ETag>{etag}</ETag></Part>"
            ));
        }
        xml.push_str("</CompleteMultipartUpload>");
        let query = q(&[("uploadId", id)]);
        let c = Call {
            class: OpClass::A,
            method: Method::POST,
            key,
            query,
            headers: Vec::new(),
            body: Some(xml.into_bytes()),
        };
        let resp = self.call(c).await?;
        ok_or(&resp, key)?;
        if errors::error_code(&resp.body).is_some() {
            return Err(errors::from_response(&resp, key.as_str()));
        }
        Ok(())
    }

    /// Abort an upload, discarding its parts.
    pub async fn abort_multipart(&self, key: &ObjectKey, id: &str) -> Result<()> {
        self.ops.record(Op::Delete);
        let query = q(&[("uploadId", id)]);
        let c = Call {
            class: OpClass::A,
            method: Method::DELETE,
            key,
            query,
            headers: Vec::new(),
            body: None,
        };
        let resp = self.call(c).await?;
        ok_or(&resp, key)
    }
}
