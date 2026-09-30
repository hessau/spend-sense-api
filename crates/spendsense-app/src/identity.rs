use async_trait::async_trait;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub issuer: String,
    pub subject: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub id: i64,
    pub email: String,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
}

impl User {
    pub fn missing_fields(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if self.username.is_none() {
            missing.push("username");
        }
        if self.first_name.is_none() {
            missing.push("first_name");
        }
        if self.last_name.is_none() {
            missing.push("last_name");
        }
        missing
    }

    pub fn is_complete(&self) -> bool {
        self.missing_fields().is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdentityLookup {
    Unknown,
    Inactive,
    Active(User),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionInput {
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompleteFields {
    pub username: String,
    pub first_name: String,
    pub last_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdentityError {
    Storage,
    Inactive,
    EmailTaken,
    UsernameTaken,
    InvalidEmail,
    InvalidUsername,
    UsernameIsEmail,
    MissingField(&'static str),
    InvalidField(&'static str),
}

#[async_trait]
pub trait IdentityStore: Send + Sync {
    async fn lookup(&self, identity: &Identity) -> Result<IdentityLookup, IdentityError>;
    async fn provision(&self, identity: &Identity, email: &str) -> Result<User, IdentityError>;
    async fn complete(
        &self,
        identity: &Identity,
        fields: &CompleteFields,
    ) -> Result<User, IdentityError>;
}

pub struct UserProfiles {
    store: Arc<dyn IdentityStore>,
}

impl UserProfiles {
    pub fn new(store: Arc<dyn IdentityStore>) -> Self {
        Self { store }
    }

    pub async fn lookup(&self, identity: &Identity) -> Result<IdentityLookup, IdentityError> {
        self.store.lookup(identity).await
    }

    pub async fn provision(&self, identity: &Identity, email: &str) -> Result<User, IdentityError> {
        if !valid_email(email) {
            return Err(IdentityError::InvalidEmail);
        }
        self.store.provision(identity, email).await
    }

    pub async fn complete(
        &self,
        identity: &Identity,
        input: CompletionInput,
    ) -> Result<User, IdentityError> {
        let user = match self.store.lookup(identity).await? {
            IdentityLookup::Active(user) => user,
            IdentityLookup::Inactive => return Err(IdentityError::Inactive),
            IdentityLookup::Unknown => return Err(IdentityError::Storage),
        };
        let fields = merge_completion(&user, &input)?;
        self.store.complete(identity, &fields).await
    }
}

pub fn valid_email(email: &str) -> bool {
    if email != email.trim() || email.len() > 255 {
        return false;
    }
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    if local.is_empty()
        || local.len() > 64
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
        || domain.is_empty()
        || domain.len() > 253
        || domain.contains('@')
    {
        return false;
    }
    if !local
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b".!#$%&'*+-/=?^_`{|}~".contains(&byte))
    {
        return false;
    }
    let labels: Vec<_> = domain.split('.').collect();
    labels.len() >= 2
        && labels.last().is_some_and(|label| label.len() >= 2)
        && labels.iter().all(|label| {
            (1..=63).contains(&label.len())
                && label
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphanumeric)
                && label
                    .as_bytes()
                    .last()
                    .is_some_and(u8::is_ascii_alphanumeric)
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

pub fn valid_username(username: &str) -> bool {
    (3..=30).contains(&username.len())
        && username
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

fn merge_completion(user: &User, input: &CompletionInput) -> Result<CompleteFields, IdentityError> {
    let username = user
        .username
        .as_ref()
        .or(input.username.as_ref())
        .ok_or(IdentityError::MissingField("username"))?
        .clone();
    if !valid_username(&username) {
        return Err(IdentityError::InvalidUsername);
    }
    if username.eq_ignore_ascii_case(&user.email) {
        return Err(IdentityError::UsernameIsEmail);
    }
    let name = |stored: &Option<String>, supplied: &Option<String>, field| {
        let value = stored
            .as_ref()
            .or(supplied.as_ref())
            .ok_or(IdentityError::MissingField(field))?
            .trim()
            .to_owned();
        if value.is_empty() || value.chars().count() > 100 || value.chars().any(char::is_control) {
            return Err(IdentityError::InvalidField(field));
        }
        Ok(value)
    };
    Ok(CompleteFields {
        username,
        first_name: name(&user.first_name, &input.first_name, "first_name")?,
        last_name: name(&user.last_name, &input.last_name, "last_name")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_user_reports_exact_missing_fields() {
        let user = User {
            id: 1,
            email: "a@example.com".into(),
            username: Some("alice".into()),
            first_name: None,
            last_name: None,
        };
        assert_eq!(user.missing_fields(), vec!["first_name", "last_name"]);
        assert!(!user.is_complete());
        let values = merge_completion(
            &user,
            &CompletionInput {
                username: Some("ignored".into()),
                first_name: Some(" Alice ".into()),
                last_name: Some(" Smith ".into()),
            },
        )
        .unwrap();
        assert_eq!(values.username, "alice");
        assert_eq!(values.first_name, "Alice");
        assert_eq!(values.last_name, "Smith");
    }

    #[test]
    fn rejects_missing_or_unsafe_completion() {
        let user = User {
            id: 1,
            email: "a@example.com".into(),
            username: None,
            first_name: None,
            last_name: None,
        };
        let input = CompletionInput {
            username: Some("alice".into()),
            first_name: Some("Alice".into()),
            last_name: None,
        };
        assert_eq!(
            merge_completion(&user, &input),
            Err(IdentityError::MissingField("last_name"))
        );
        for invalid in [" ".to_owned(), "A\nB".to_owned(), "a".repeat(101)] {
            let input = CompletionInput {
                username: Some("alice".into()),
                first_name: Some(invalid),
                last_name: Some("Smith".into()),
            };
            assert_eq!(
                merge_completion(&user, &input),
                Err(IdentityError::InvalidField("first_name"))
            );
        }
        let input = CompletionInput {
            username: Some("a".into()),
            first_name: Some("Alice".into()),
            last_name: Some("Smith".into()),
        };
        assert_eq!(
            merge_completion(&user, &input),
            Err(IdentityError::InvalidUsername)
        );
        let user = User {
            email: "alice@example.com".into(),
            ..user
        };
        let input = CompletionInput {
            username: Some("ALICE@EXAMPLE.COM".into()),
            first_name: Some("Alice".into()),
            last_name: Some("Smith".into()),
        };
        assert_eq!(
            merge_completion(&user, &input),
            Err(IdentityError::InvalidUsername)
        );
    }

    #[test]
    fn validates_provider_email() {
        assert!(!valid_email("bad"));
        assert!(!valid_email("a@.com"));
        assert!(!valid_email("a@b..com"));
        assert!(valid_email("alice+test@example.com"));
    }
}
