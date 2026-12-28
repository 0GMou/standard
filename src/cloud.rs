//! What a lab can never make in the account of the learner.

/// The services that manage keys or permissions, in lower case. With one of them, a certification could
/// give itself permission for anything in the account.
const KEYS: [&str; 8] = [
    "iam",
    "sts",
    "organizations",
    "sso",
    "sso-directory",
    "identitystore",
    "rolesanywhere",
    // What a stack changes is done with the permissions of the stack.
    "cloudformation",
];

/// The service of a type of resource, as `ec2` in `AWS::EC2::VPC`.
pub fn service(kind: &str) -> Option<String> {
    kind.split("::").nth(1).map(str::to_lowercase)
}

/// Whether a service manages keys or permissions.
pub fn gives_keys(service: &str) -> bool {
    KEYS.contains(&service)
}

/// The same, by the type of one of its resources.
pub fn manages_keys(kind: &str) -> bool {
    service(kind).is_some_and(|service| gives_keys(&service))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_type_that_manages_keys_is_known_by_its_service() {
        for kind in ["AWS::IAM::Role", "aws::iam::User", "AWS::SSO::Assignment"] {
            assert!(manages_keys(kind), "{kind}");
        }
        for kind in ["AWS::EC2::VPC", "AWS::S3::Bucket", "IAM", ""] {
            assert!(!manages_keys(kind), "{kind}");
        }
    }

    #[test]
    fn the_format_names_every_service_that_manages_keys() {
        let format = include_str!("../docs/format.md");
        let start = "- The types of the services that manage keys or permissions";
        let line = format.lines().find(|line| line.starts_with(start));
        for service in KEYS {
            assert!(line.unwrap().contains(&format!("`{service}`")), "{service}");
        }
    }
}
