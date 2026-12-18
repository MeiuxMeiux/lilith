//! Single-object calls (put/get/head/delete). Each call bumps the S5-01 op counter once.

use lilith_egress::Method;

use super::{errors, Call, R2Store};
use crate::{ObjectKey, ObjectMeta, Op, OpClass, Result, StorageError};

/// Per-put headers. `None` falls back to the bucket default cache control.
#[derive(Debug, Clone, Default)]
pub struct PutOptions {
    pub cache_control: Option<String>,
    pub content_type: Option<String>,
}

impl R2Store {
    pub(super) fn put_headers(&self, o: &PutOptions) -> Result<Vec<(String, String)>> {
        let mut h = Vec::new();
        let cc = o.cache_control.as_ref().or(self.cfg.cache_control.as_ref());
        for (name, v) in [
            ("cache-control", cc),
            ("content-type", o.content_type.as_ref()),
        ] {
            if let Some(v) = v {
                if v.is_empty() || !v.bytes().all(|b| (0x20..0x7f).contains(&b)) {
                    return Err(StorageError::BadConfig(
                        "header values must be printable ASCII",
                    ));
                }
                h.push((name.to_string(), v.clone()));
            }
        }
        Ok(h)
    }

    /// PUT one object (multipart at or above the bucket threshold).
    pub async fn put_object(&self, key: &ObjectKey, bytes: &[u8], o: &PutOptions) -> Result<()> {
        if bytes.len() >= self.cfg.multipart_threshold {
            return self.put_large(key, bytes, o).await;
        }
        self.ops.record(Op::Put);
        let headers = self.put_headers(o)?;
        let c = Call {
            class: OpClass::A,
            method: Method::PUT,
            key,
            query: Vec::new(),
            headers,
            body: Some(bytes.to_vec()),
        };
        let resp = self.call(c).await?;
        ok_or(&resp, key)
    }

    /// GET the whole object (capped by the read capability's byte limit).
    pub async fn get_object(&self, key: &ObjectKey) -> Result<Vec<u8>> {
        self.ops.record(Op::Get);
        let resp = self.call(simple(OpClass::B, Method::GET, key)).await?;
        ok_or(&resp, key)?;
        Ok(resp.body)
    }

    /// HEAD: size, or `None` when absent.
    pub async fn head_object(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>> {
        self.ops.record(Op::Head);
        let resp = self.call(simple(OpClass::B, Method::HEAD, key)).await?;
        if resp.status == 404 {
            return Ok(None);
        }
        ok_or(&resp, key)?;
        let size = resp.header("content-length").and_then(|v| v.parse().ok());
        let size = size.ok_or(StorageError::Remote {
            status: resp.status,
            code: "NoContentLength".into(),
        })?;
        Ok(Some(ObjectMeta { size }))
    }

    /// DELETE one key. S3 answers 204 either way, so a head decides the return value.
    pub async fn delete_object(&self, key: &ObjectKey) -> Result<bool> {
        if self.head_object(key).await?.is_none() {
            return Ok(false);
        }
        self.ops.record(Op::Delete);
        let resp = self.call(simple(OpClass::A, Method::DELETE, key)).await?;
        ok_or(&resp, key)?;
        Ok(true)
    }
}

pub(super) fn simple(class: OpClass, method: Method, key: &ObjectKey) -> Call<'_> {
    Call {
        class,
        method,
        key,
        query: Vec::new(),
        headers: Vec::new(),
        body: None,
    }
}

pub(super) fn ok_or(resp: &lilith_egress::Response, key: &ObjectKey) -> Result<()> {
    match resp.status {
        200..=299 => Ok(()),
        _ => Err(errors::from_response(resp, key.as_str())),
    }
}
