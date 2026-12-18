//! XML multipart replay on GCS: create, parts, complete; failure aborts; abort of a
//! gone upload is typed.

use super::tests::{fx, k};
use crate::r2::MIN_PART;
use crate::{ObjectStore, StorageError};

#[test]
fn large_put_goes_multipart_and_completes() {
    let f = fx();
    let body = vec![b'n'; MIN_PART + 3];
    f.store.put(&k("dl/big.bin"), &body).unwrap();
    let o = f.store.ops();
    // create + 2 parts + complete, no abort.
    assert_eq!((o.puts, o.deletes), (4, 0));
}

#[test]
fn failed_part_aborts_the_upload() {
    let f = fx();
    let body = vec![b'n'; MIN_PART + 3];
    match f.store.put(&k("dl/fail.bin"), &body) {
        Err(StorageError::Remote { status: 500, code }) => assert_eq!(code, "InternalError"),
        other => panic!("{other:?}"),
    }
    let o = f.store.ops();
    assert_eq!((o.puts, o.deletes), (2, 1), "create + part 1, then abort");
}

#[test]
fn abort_of_unknown_upload_is_typed() {
    let f = fx();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let r = rt.block_on(
        f.store
            .abort_multipart(&k("dl/gone.bin"), "nocturne-upload-9"),
    );
    match r {
        Err(StorageError::Remote { status: 404, code }) => assert_eq!(code, "NoSuchUpload"),
        other => panic!("{other:?}"),
    }
}
