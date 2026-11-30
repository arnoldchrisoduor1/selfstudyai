use study_core::{NewSubject, Subject};

use crate::error::StorageError;
use crate::repos::SubjectRepository;
use crate::Store;

pub async fn seed_subject(store: &Store) -> Result<Subject, StorageError> {
    store
        .create_subject(NewSubject {
            name: "Fixture".into(),
            description: None,
            category: None,
            level: None,
            archived: false,
        })
        .await
}
