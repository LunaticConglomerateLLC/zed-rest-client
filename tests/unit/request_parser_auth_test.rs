//! Unit tests for the advanced `@`-auth directive parser (Feature 005, T007).

use zed_rest_client::auth::config::AuthConfig;
use zed_rest_client::FileContext;

fn parse_one(block: &str) -> zed_rest_client::HttpRequest {
    let lines: Vec<&str> = block.lines().collect();
    FileContext::parse_request_block(&lines, 0)
        .unwrap_or_else(|e| panic!("block failed to parse: {e}"))
}

fn parse_result(
    block: &str,
) -> Result<zed_rest_client::HttpRequest, zed_rest_client::RequestParseError> {
    let lines: Vec<&str> = block.lines().collect();
    FileContext::parse_request_block(&lines, 0)
}

#[test]
fn auth_digest_sets_digest_config() {
    let request = parse_one("@auth digest\nGET http://localhost/dir/index.html\n");

    let config = request
        .auth_config()
        .expect("expected an auth config for @auth digest");
    match config {
        AuthConfig::Digest { username, password } => {
            assert_eq!(username, "{{username}}");
            assert_eq!(password, "{{password}}");
        }
        other => panic!("expected Digest config, got {:?}", other),
    }
    assert!(request.auth_directive().is_none());
}

#[test]
fn auth_digest_with_arguments_falls_through_to_error() {
    // The digest scheme takes zero arguments; extra args must make the block
    // fail rather than be silently ignored.
    let result = parse_result("@auth digest admin s3cret\nGET http://localhost/\n");
    assert!(result.is_err());
}

#[test]
fn cert_directive_captures_path() {
    let request = parse_one("@cert ./fixtures/certs/client.pfx\nGET http://localhost/\n");

    let config = request
        .auth_config()
        .expect("expected an auth config for @cert");
    match config {
        AuthConfig::ClientCert { path, cert_pass } => {
            assert_eq!(path.as_deref(), Some("./fixtures/certs/client.pfx"));
            assert!(cert_pass.is_none());
        }
        other => panic!("expected ClientCert config, got {:?}", other),
    }
}

#[test]
fn cert_pass_captures_variable_reference() {
    let request = parse_one("@cert-pass {{cert_pass}}\nGET http://localhost/\n");

    let config = request
        .auth_config()
        .expect("expected an auth config for @cert-pass");
    match config {
        AuthConfig::ClientCert { path, cert_pass } => {
            assert!(path.is_none());
            assert_eq!(cert_pass.as_deref(), Some("{{cert_pass}}"));
        }
        other => panic!("expected ClientCert config, got {:?}", other),
    }
}

#[test]
fn cert_pass_without_cert_is_parsed_but_marked_for_validation() {
    // Parser stays Option-based: an orphan `@cert-pass` becomes a
    // `ClientCert { path: None, cert_pass: Some(..) }` config. Executor-side
    // validation then rejects it with `InvalidAuthDirective`.
    let request = parse_one("@cert-pass {{cert_pass}}\nGET http://localhost/\n");

    let config = request.auth_config().expect("expected a config");
    match config {
        AuthConfig::ClientCert { path, cert_pass } => {
            assert!(path.is_none());
            assert_eq!(cert_pass.as_deref(), Some("{{cert_pass}}"));
        }
        other => panic!("expected ClientCert config, got {:?}", other),
    }
}

#[test]
fn aws_sign_v4_parses_region_service_profile() {
    let request = parse_one("@aws-sign-v4 us-east-1 s3 work\nGET http://localhost/\n");

    let config = request
        .auth_config()
        .expect("expected an auth config for @aws-sign-v4");
    match config {
        AuthConfig::AwsSigV4 {
            region,
            service,
            profile,
        } => {
            assert_eq!(region, "us-east-1");
            assert_eq!(service, "s3");
            assert_eq!(profile.as_deref(), Some("work"));
        }
        other => panic!("expected AwsSigV4 config, got {:?}", other),
    }
}

#[test]
fn aws_sign_v4_optional_profile_is_none() {
    let request = parse_one("@aws-sign-v4 us-east-1 dynamodb\nGET http://localhost/\n");

    let config = request
        .auth_config()
        .expect("expected an auth config for @aws-sign-v4");
    match config {
        AuthConfig::AwsSigV4 { profile, .. } => assert!(profile.is_none()),
        other => panic!("expected AwsSigV4 config, got {:?}", other),
    }
}

#[test]
fn aws_sign_v4_missing_arguments_falls_through() {
    let result = parse_result("@aws-sign-v4 us-east-1\nGET http://localhost/\n");
    assert!(result.is_err());
}

#[test]
fn azure_ad_parses_three_and_four_arguments() {
    for (block, expected_scope) in [
        (
            "@azure-ad tenant client_id client_secret\nGET http://localhost/\n",
            None,
        ),
        (
            "@azure-ad tenant client_id client_secret waypoint\nGET http://localhost/\n",
            Some("waypoint".to_string()),
        ),
    ] {
        let request = parse_one(block);
        let config = request
            .auth_config()
            .expect("expected an auth config for @azure-ad");
        match config {
            AuthConfig::AzureAd {
                tenant,
                client_id,
                client_secret,
                scope,
            } => {
                assert_eq!(tenant, "tenant");
                assert_eq!(client_id, "client_id");
                assert_eq!(client_secret, "client_secret");
                assert_eq!(scope.as_deref(), expected_scope.as_deref());
            }
            other => panic!("expected AzureAd config, got {:?}", other),
        }
    }
}

#[test]
fn azure_ad_missing_arguments_falls_through() {
    let result = parse_result("@azure-ad tenant client_id\nGET http://localhost/\n");
    assert!(result.is_err());
}

#[test]
fn last_auth_directive_wins() {
    let request =
        parse_one("@auth bearer {{token1}}\n@auth basic {{u2}} {{p2}}\nGET http://localhost/\n");

    // Last directive (`@auth basic`) wins: `auth` is Some(basic), config None.
    assert!(request.auth_config().is_none());
    assert!(request.auth_directive().is_some());
}

#[test]
fn digest_directive_clears_prior_auth_directive() {
    let request = parse_one("@auth bearer {{token}}\n@auth digest\nGET http://localhost/\n");

    assert!(request.auth_directive().is_none());
    assert!(request.auth_config().is_some());
    match request.auth_config().unwrap() {
        AuthConfig::Digest { .. } => {}
        other => panic!("expected Digest config, got {:?}", other),
    }
}
