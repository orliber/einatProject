//! End-to-end tests of the vault's security properties. Fabricated data only.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::fs;

use dv_domain::{
    Author, CaseMeta, ChatRole, DraftStatus, FoundName, IdentityInput, IdentitySource, InputKind,
    Role,
};
use dv_vault::{Argon2Params, AuditEvent, Secret, Vault, VaultError};

const PASSWORD: &str = "כלב ירוק רץ מהר בגינה";

fn new_vault() -> (tempfile::TempDir, Vault, String) {
    let dir = tempfile::tempdir().unwrap();
    let created = Vault::create(dir.path(), PASSWORD, Argon2Params::TEST).unwrap();
    let recovery = created.recovery_key.to_string();
    (dir, created.vault, recovery)
}

fn noam(vault: &mut Vault) -> String {
    let case = vault
        .create_case(&CaseMeta {
            code: "TEST-0001".into(),
            ..CaseMeta::default()
        })
        .unwrap();
    vault
        .set_identities(
            &case,
            &[
                IdentityInput {
                    id: None,
                    role: Role::Child,
                    value: "נועם".into(),
                    aliases: vec!["נועמי".into()],
                },
                IdentityInput {
                    id: None,
                    role: Role::Teacher,
                    value: "מיכל".into(),
                    aliases: vec![],
                },
            ],
        )
        .unwrap();
    vault
        .add_input(
            &case,
            InputKind::Kindergarten,
            "שיחה עם הגננת",
            "מיכל סיפרה שנועם מתקשה במעברים",
        )
        .unwrap();
    case
}

/// Bytes of every file in the vault directory.
fn all_bytes(dir: &std::path::Path) -> Vec<u8> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        out.extend(fs::read(entry.path()).unwrap_or_default());
    }
    out
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

#[test]
fn nothing_readable_is_written_to_disk() {
    let (dir, mut vault, _) = new_vault();
    noam(&mut vault);
    drop(vault);
    let bytes = all_bytes(dir.path());
    for secret in [
        "נועם",
        "נועמי",
        "מיכל",
        "מתקשה במעברים",
        "TEST-0001",
        PASSWORD,
    ] {
        assert!(
            !contains(&bytes, secret),
            "{secret} found in plaintext on disk"
        );
    }
    assert!(
        !contains(&bytes, "SQLite format 3"),
        "database files must be encrypted"
    );
}

#[test]
fn unlock_with_password_and_with_recovery_key() {
    let (dir, mut vault, recovery) = new_vault();
    let case = noam(&mut vault);
    drop(vault);

    let vault = Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    assert_eq!(vault.identities(&case).unwrap()[0].value, "נועם");
    drop(vault);

    let vault = Vault::unlock_with_recovery(dir.path(), &recovery.to_lowercase()).unwrap();
    assert_eq!(
        vault.inputs(&case).unwrap()[0].content,
        "מיכל סיפרה שנועם מתקשה במעברים"
    );
    assert!(vault.integrity().audit_ok && vault.integrity().header_ok);
}

#[test]
fn wrong_secrets_are_rejected() {
    let (dir, vault, _) = new_vault();
    drop(vault);
    assert!(matches!(
        Vault::unlock_with_password(dir.path(), "סיסמה שגויה לגמרי"),
        Err(VaultError::WrongSecret)
    ));
    let other = dv_vault::recovery::format(&dv_vault::crypto::Key32::random().unwrap());
    assert!(matches!(
        Vault::unlock_with_recovery(dir.path(), &other),
        Err(VaultError::WrongSecret)
    ));
}

#[test]
fn sign_in_with_google_needs_both_keys_and_resets_the_password() {
    use dv_vault::crypto::Key32;
    use dv_vault::recovery::google_account_tag;

    let (dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    assert!(!vault.has_google_slot());
    assert_eq!(Vault::google_slot(dir.path()).unwrap().1, None);

    // Turning it on needs the current password.
    let drive = Key32::random().unwrap();
    let computer = Key32::random().unwrap();
    let tag = google_account_tag(vault.vault_id(), "google-account-1");
    assert!(vault
        .set_google_slot(
            Secret::Password("סיסמה שגויה לגמרי"),
            &drive,
            &computer,
            &tag
        )
        .is_err());
    vault
        .set_google_slot(Secret::Password(PASSWORD), &drive, &computer, &tag)
        .unwrap();
    assert!(vault.has_google_slot());
    drop(vault);
    assert_eq!(Vault::google_slot(dir.path()).unwrap().1, Some(tag.clone()));

    // Nothing in the vault folder is the Drive key.
    assert!(!contains(
        &all_bytes(dir.path()),
        &dv_vault::recovery::drive_key_text(&drive)
    ));

    // The Drive key alone (a broken-into Google account) opens nothing, nor does the
    // computer key alone, nor another key.
    let other = Key32::random().unwrap();
    for (d, c) in [(&drive, &other), (&other, &computer), (&computer, &drive)] {
        assert!(matches!(
            Vault::unlock_with_google(dir.path(), d, c),
            Err(VaultError::WrongSecret)
        ));
    }
    let mut vault = Vault::unlock_with_google(dir.path(), &drive, &computer).unwrap();
    assert_eq!(vault.identities(&case).unwrap()[0].value, "נועם");
    assert!(vault.integrity().header_ok && vault.integrity().audit_ok);
    let new_password = "חתול כחול ישן על הגדר";
    vault
        .rekey_password(
            Secret::Google {
                drive: &drive,
                computer: &computer,
            },
            new_password,
            Argon2Params::TEST,
        )
        .unwrap();
    drop(vault);
    assert!(Vault::unlock_with_password(dir.path(), PASSWORD).is_err());
    let mut vault = Vault::unlock_with_password(dir.path(), new_password).unwrap();

    // A second account replaces the first; turning it off removes the slot.
    let second = Key32::random().unwrap();
    vault
        .set_google_slot(Secret::Password(new_password), &second, &computer, "other")
        .unwrap();
    drop(vault);
    assert!(Vault::unlock_with_google(dir.path(), &drive, &computer).is_err());
    let mut vault = Vault::unlock_with_google(dir.path(), &second, &computer).unwrap();
    vault
        .remove_google_slot(Secret::Password(new_password))
        .unwrap();
    assert!(!vault.has_google_slot());
    drop(vault);
    assert!(matches!(
        Vault::unlock_with_google(dir.path(), &second, &computer),
        Err(VaultError::WrongSecret)
    ));
    assert_eq!(Vault::google_slot(dir.path()).unwrap().1, None);
}

#[test]
fn a_backup_with_a_google_slot_does_not_open_with_the_drive_key_alone() {
    use dv_vault::crypto::Key32;
    let (_dir, mut vault, _) = new_vault();
    let drive = Key32::random().unwrap();
    let computer = Key32::random().unwrap();
    vault
        .set_google_slot(Secret::Password(PASSWORD), &drive, &computer, "tag")
        .unwrap();
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("b.vaultbak");
    vault.write_backup(&dest).unwrap();
    let bytes = fs::read(&dest).unwrap();
    let target = tempfile::tempdir().unwrap();
    let guess = Key32::random().unwrap();
    assert!(Vault::restore_backup(
        &bytes,
        target.path(),
        Secret::Google {
            drive: &drive,
            computer: &guess
        }
    )
    .is_err());
}

/// SEC3: the half of the Google key on this computer never travels in a backup. The file is
/// in the vault folder, and the backup is built from the databases and the header only.
#[test]
fn the_computer_half_of_the_google_key_is_not_in_a_backup() {
    use dv_vault::crypto::Key32;
    let (dir, mut vault, _) = new_vault();
    let computer = Key32::random().unwrap();
    vault
        .set_google_slot(
            Secret::Password(PASSWORD),
            &Key32::random().unwrap(),
            &computer,
            "tag",
        )
        .unwrap();
    let marker = "google-computer-half-marker";
    fs::write(
        dv_vault::computer_key::path(dir.path()),
        [marker.as_bytes(), computer.as_bytes()].concat(),
    )
    .unwrap();
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("b.vaultbak");
    vault.write_backup(&dest).unwrap();
    let bytes = fs::read(&dest).unwrap();
    assert!(!contains(&bytes, marker));
    assert!(!bytes.windows(32).any(|w| w == computer.as_bytes()));
    let target = tempfile::tempdir().unwrap();
    Vault::restore_backup(&bytes, target.path(), Secret::Password(PASSWORD)).unwrap();
    assert!(!dv_vault::computer_key::path(target.path()).exists());
}

#[test]
fn a_changed_google_slot_is_caught_by_the_header_check() {
    use dv_vault::crypto::Key32;
    let (dir, mut vault, _) = new_vault();
    let key = Key32::random().unwrap();
    vault
        .set_google_slot(Secret::Password(PASSWORD), &key, &key, "tag")
        .unwrap();
    drop(vault);
    // Someone swaps the account tag (to make the lock screen offer another account).
    let path = dir.path().join("vault.header");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("\"tag\"", "\"evil\"")).unwrap();
    let vault = Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    assert!(!vault.integrity().header_ok);
}

#[test]
fn weak_passwords_are_refused_at_creation() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        Vault::create(dir.path(), "1234", Argon2Params::TEST),
        Err(VaultError::Policy(_))
    ));
}

#[test]
fn tags_are_stable_and_identities_are_per_case() {
    let (_dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    let ids = vault.identities(&case).unwrap();
    assert_eq!(ids[0].tag, "[ילד]");
    assert_eq!(ids[1].tag, "[גננת]");

    // Editing the child's spelling keeps the tag; adding a doctor gets a numbered tag.
    let mut edit: Vec<IdentityInput> = ids
        .iter()
        .map(|i| IdentityInput {
            id: Some(i.id.clone()),
            role: i.role,
            value: i.value.clone(),
            aliases: i.aliases.clone(),
        })
        .collect();
    edit[0].value = "נעם".into();
    edit.push(IdentityInput {
        id: None,
        role: Role::Doctor,
        value: "ד\"ר אבנר שטרן".into(),
        aliases: vec![],
    });
    let after = vault.set_identities(&case, &edit).unwrap();
    assert_eq!(after[0].tag, "[ילד]");
    assert_eq!(after[0].value, "נעם");
    assert_eq!(after[2].tag, "[רופא_1]");

    let other = vault.create_case(&CaseMeta::default()).unwrap();
    assert!(vault.identities(&other).unwrap().is_empty());
    assert_eq!(vault.all_identities().unwrap().len(), 3);
}

/// A name the filter hid on its own becomes an identity of the case with its source and
/// reason, survives a relock, keeps them through an edit of the list, and can be removed.
#[test]
fn found_names_are_kept_with_their_source() {
    let (dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    let found = |value: &str, role, source| FoundName {
        value: value.into(),
        role,
        source,
        reason: "אחרי 'הגננת'".into(),
    };
    let added = vault
        .add_found_names(
            &case,
            &[
                found("אסתי", Role::Teacher, IdentitySource::Auto),
                found("נועם", Role::Other, IdentitySource::Auto),
                found("רקס", Role::Other, IdentitySource::Metadata),
                found("אסתי", Role::Other, IdentitySource::Auto),
            ],
        )
        .unwrap();
    // "נועם" is already the child; the second "אסתי" is the same name.
    assert_eq!(added.len(), 2);
    assert_eq!(added[0].tag, "[גננת_2]");
    assert_eq!(added[1].tag, "[אדם_1]");
    vault.lock().unwrap();

    let mut vault = Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    let ids = vault.identities(&case).unwrap();
    assert_eq!(ids.len(), 4);
    assert_eq!(ids[0].source, IdentitySource::Manual);
    assert_eq!(ids[2].source, IdentitySource::Auto);
    assert_eq!(ids[2].reason, "אחרי 'הגננת'");
    assert_eq!(ids[3].source, IdentitySource::Metadata);

    // Saving the list keeps every source, also with a changed role (a new tag).
    let mut edit: Vec<IdentityInput> = ids
        .iter()
        .map(|i| IdentityInput {
            id: Some(i.id.clone()),
            role: i.role,
            value: i.value.clone(),
            aliases: i.aliases.clone(),
        })
        .collect();
    edit[3].role = Role::Relative;
    let after = vault.set_identities(&case, &edit).unwrap();
    assert_eq!(after[2].source, IdentitySource::Auto);
    let relative = after.iter().find(|i| i.role == Role::Relative).unwrap();
    assert_eq!(relative.source, IdentitySource::Metadata);
    assert_eq!(relative.tag, "[קרוב_משפחה_1]");

    vault.remove_identity(&case, &after[2].id).unwrap();
    assert!(!vault
        .identities(&case)
        .unwrap()
        .iter()
        .any(|i| i.value == "אסתי"));
}

#[test]
fn deleting_a_case_shreds_everything_that_belonged_to_it() {
    let (dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    vault
        .add_message(
            &case,
            "kindergarten",
            ChatRole::User,
            "[גננת] סיפרה ש[ילד] מתקשה",
            &[],
            false,
        )
        .unwrap();
    vault.delete_case(&case).unwrap();
    assert!(vault.list_cases().unwrap().is_empty());
    assert!(vault.all_identities().unwrap().is_empty());
    assert!(matches!(vault.inputs(&case), Err(VaultError::NotFound)));
    drop(vault);
    let vault = Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    assert!(vault.list_cases().unwrap().is_empty());
}

#[test]
fn drafts_and_chat_are_stored_tagged_and_approval_is_tracked() {
    let (_dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    let msg = vault
        .add_message(
            &case,
            "kindergarten",
            ChatRole::User,
            "[גננת] סיפרה ש[ילד]…",
            &["שם הילד".into()],
            false,
        )
        .unwrap();
    assert_eq!(vault.messages(&case, "kindergarten").unwrap(), vec![msg]);

    let p = vault
        .add_draft(
            &case,
            "kindergarten",
            "[ילד] מתקשה במעברים.",
            Author::Ai,
            &["input:1".into()],
        )
        .unwrap();
    assert_eq!(p.status, DraftStatus::Proposed);
    vault
        .set_draft_status(&case, &p.id, DraftStatus::Approved)
        .unwrap();
    assert_eq!(
        vault.approved_sections(&case).unwrap(),
        vec!["kindergarten".to_owned()]
    );
    let summary = &vault.list_cases().unwrap()[0];
    assert_eq!(summary.child_name.as_deref(), Some("נועם"));
    assert_eq!(summary.approved_sections, vec!["kindergarten".to_owned()]);
    // A draft waiting in the section: the list counts it as the case's page does, not yet
    // approved; what feeds the closing sections is still the approved text.
    vault
        .add_draft(
            &case,
            "kindergarten",
            "[ילד] משחק עם חברים.",
            Author::Ai,
            &[],
        )
        .unwrap();
    assert!(vault.list_cases().unwrap()[0].approved_sections.is_empty());
    assert_eq!(
        vault.approved_sections(&case).unwrap(),
        vec!["kindergarten".to_owned()]
    );
}

#[test]
fn earlier_wordings_of_a_paragraph_are_kept_sealed_and_can_be_brought_back() {
    let (dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    let p = vault
        .add_draft(
            &case,
            "kindergarten",
            "[ילד] מתקשה במעברים.",
            Author::Ai,
            &[],
        )
        .unwrap();
    assert!(vault.draft_versions(&case, &p.id).unwrap().is_empty());

    // Claude rewrites its proposal, then she edits it: both earlier wordings are kept.
    assert!(vault
        .rewrite_proposal(&case, &p.id, "[ילד] מתקשה מעט במעברים בין פעילויות.", &[])
        .unwrap());
    vault
        .edit_draft(&case, &p.id, "[ילד] מתקשה במעברים בין פעילויות בגן.")
        .unwrap();
    // Saving the same text again keeps nothing new.
    vault
        .edit_draft(&case, &p.id, "[ילד] מתקשה במעברים בין פעילויות בגן.")
        .unwrap();
    let versions = vault.draft_versions(&case, &p.id).unwrap();
    let texts: Vec<&str> = versions.iter().map(|v| v.text_tagged.as_str()).collect();
    assert_eq!(
        texts,
        vec![
            "[ילד] מתקשה מעט במעברים בין פעילויות.",
            "[ילד] מתקשה במעברים."
        ]
    );
    assert!(versions.iter().all(|v| v.author == Author::Ai));
    assert_eq!(
        vault.drafts_with_versions(&case).unwrap(),
        vec![p.id.clone()]
    );

    // A new wording she approves takes the old one's history with it.
    vault
        .propose_rewording(&case, &p.id, "בגן, [ילד] מתקשה במעברים.", &[])
        .unwrap();
    let new_id = vault
        .drafts(&case, "kindergarten")
        .unwrap()
        .into_iter()
        .find(|d| d.replaces.as_deref() == Some(p.id.as_str()))
        .unwrap()
        .id;
    vault
        .set_draft_status(&case, &new_id, DraftStatus::Approved)
        .unwrap();
    let chain = vault.draft_versions(&case, &new_id).unwrap();
    assert_eq!(chain.len(), 3);
    assert_eq!(chain[0].id, p.id);
    assert_eq!(chain[0].author, Author::User);

    // Bringing back Claude's first wording: approved, Claude's again, and the current one kept.
    let first = chain.last().unwrap().id.clone();
    vault.restore_draft_version(&case, &new_id, &first).unwrap();
    let now = vault
        .drafts(&case, "kindergarten")
        .unwrap()
        .into_iter()
        .find(|d| d.id == new_id)
        .unwrap();
    assert_eq!(now.text_tagged, "[ילד] מתקשה במעברים.");
    assert_eq!(now.status, DraftStatus::Approved);
    assert_eq!(now.author, Author::Ai);
    assert_eq!(
        vault.draft_versions(&case, &new_id).unwrap()[0].text_tagged,
        "בגן, [ילד] מתקשה במעברים."
    );
    assert!(matches!(
        vault.restore_draft_version(&case, &new_id, "not-a-version"),
        Err(VaultError::NotFound)
    ));

    // Sealed at rest: no wording is readable in the files.
    let bytes = all_bytes(dir.path());
    let needle = "מתקשה מעט במעברים".as_bytes();
    assert!(!bytes.windows(needle.len()).any(|w| w == needle));

    // Erasing the case erases its versions.
    vault.delete_case(&case).unwrap();
    assert!(vault.draft_versions(&case, &new_id).is_err());
}

#[test]
fn secrets_are_encrypted_and_survive_relock() {
    let (dir, mut vault, _) = new_vault();
    vault
        .set_secret("anthropic_api_key", "sk-ant-test-not-real")
        .unwrap();
    drop(vault);
    assert!(!contains(&all_bytes(dir.path()), "sk-ant-test-not-real"));
    let vault = Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    assert_eq!(
        vault
            .secret("anthropic_api_key")
            .unwrap()
            .as_deref()
            .map(String::as_str),
        Some("sk-ant-test-not-real")
    );
}

#[test]
fn password_change_and_recovery_rotation() {
    let (dir, mut vault, old_recovery) = new_vault();
    let new_password = "חתול כחול ישן על הספה";
    vault
        .rekey_password(Secret::Password(PASSWORD), new_password, Argon2Params::TEST)
        .unwrap();
    assert!(vault
        .rekey_password(
            Secret::Password("סיסמה שגויה לגמרי"),
            "עוד סיסמה ארוכה וטובה",
            Argon2Params::TEST
        )
        .is_err());
    let new_recovery = vault
        .rotate_recovery_key(Secret::Password(new_password))
        .unwrap()
        .to_string();
    assert!(vault.check_recovery_key(&new_recovery));
    assert!(!vault.check_recovery_key(&old_recovery));
    drop(vault);
    assert!(Vault::unlock_with_password(dir.path(), PASSWORD).is_err());
    assert!(Vault::unlock_with_password(dir.path(), new_password).is_ok());
    assert!(Vault::unlock_with_recovery(dir.path(), &old_recovery).is_err());
    assert!(Vault::unlock_with_recovery(dir.path(), &new_recovery).is_ok());
}

#[test]
fn a_forgotten_password_is_replaced_with_the_recovery_kit() {
    let (dir, vault, recovery) = new_vault();
    drop(vault);
    let mut vault = Vault::unlock_with_recovery(dir.path(), &recovery).unwrap();
    let new_password = "חתול כחול ישן על הספה";
    vault
        .rekey_password(
            Secret::Recovery(&recovery),
            new_password,
            Argon2Params::TEST,
        )
        .unwrap();
    assert!(vault
        .rekey_password(
            Secret::Recovery("AAAA-BBBB"),
            new_password,
            Argon2Params::TEST
        )
        .is_err());
    drop(vault);
    assert!(Vault::unlock_with_password(dir.path(), new_password).is_ok());
    // The kit still works until a new one is issued.
    assert!(Vault::unlock_with_recovery(dir.path(), &recovery).is_ok());
}

#[test]
fn audit_log_records_events_and_detects_tampering() {
    let (dir, mut vault, _) = new_vault();
    noam(&mut vault);
    let events: Vec<String> = vault
        .audit_entries(10)
        .unwrap()
        .into_iter()
        .map(|e| e.event)
        .collect();
    assert!(events.contains(&"case_created".to_owned()));
    assert!(events.contains(&"identities_changed".to_owned()));
    for e in vault.audit_entries(50).unwrap() {
        assert!(
            !e.meta.contains("נועם") && !e.meta.contains("TEST-0001"),
            "audit must hold metadata only"
        );
    }
    drop(vault);

    // Roll the header's anchor back: the next unlock must report it.
    let header_path = dir.path().join("vault.header");
    let mut header: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&header_path).unwrap()).unwrap();
    header["audit_anchor"]["seq"] = serde_json::json!(1);
    fs::write(&header_path, serde_json::to_string(&header).unwrap()).unwrap();
    let vault = Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    assert!(!vault.integrity().header_ok || !vault.integrity().audit_ok);
    assert_eq!(
        vault.audit_entries(1).unwrap()[0].event,
        AuditEvent::Unlock.as_str()
    );
}

#[test]
fn a_vault_copied_elsewhere_still_needs_the_secret() {
    let (dir, mut vault, _) = new_vault();
    noam(&mut vault);
    drop(vault);
    let copy = tempfile::tempdir().unwrap();
    for entry in fs::read_dir(dir.path()).unwrap().flatten() {
        fs::copy(entry.path(), copy.path().join(entry.file_name())).unwrap();
    }
    assert!(Vault::unlock_with_password(copy.path(), "ניחוש ארוך אבל שגוי").is_err());
    assert!(Vault::unlock_with_password(copy.path(), PASSWORD).is_ok());
}

#[test]
fn structured_data_behind_a_material_is_sealed_and_survives_relock() {
    let (dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    let input = vault
        .add_input(
            &case,
            InputKind::TestScores,
            "WPPSI-IV",
            "הבנה מילולית: 112",
        )
        .unwrap();
    assert_eq!(vault.input_data(&case, &input.id).unwrap(), None);
    vault
        .set_input_data(&case, &input.id, r#"{"note":"עבד לאט ובדייקנות"}"#)
        .unwrap();
    assert!(matches!(
        vault.set_input_data(&case, "missing", "{}"),
        Err(VaultError::NotFound)
    ));
    drop(vault);
    assert!(!contains(&all_bytes(dir.path()), "עבד לאט ובדייקנות"));
    let vault = Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    assert_eq!(
        vault.input_data(&case, &input.id).unwrap().as_deref(),
        Some(r#"{"note":"עבד לאט ובדייקנות"}"#)
    );
}

#[test]
fn where_a_material_goes_is_sealed_and_survives_relock() {
    let (dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    let a = vault
        .add_input(&case, InputKind::Intake, "אינטייק", "הלך בגיל שנה.")
        .unwrap();
    let b = vault
        .add_input(&case, InputKind::Kindergarten, "שיחה עם הגננת", "משחק לבד.")
        .unwrap();
    assert_eq!(vault.input_routing(&case, &a.id).unwrap(), None);
    let routing = r#"{"suggestion":null,"added":["סעיף-שנבחר-ביד"],"removed":[]}"#;
    vault.set_input_routing(&case, &a.id, routing).unwrap();
    assert!(matches!(
        vault.set_input_routing(&case, "missing", "{}"),
        Err(VaultError::NotFound)
    ));
    drop(vault);
    assert!(!contains(&all_bytes(dir.path()), "סעיף-שנבחר-ביד"));
    let vault = Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    assert_eq!(
        vault.input_routing(&case, &a.id).unwrap().as_deref(),
        Some(routing)
    );
    // Each material has its own; nothing leaks to its neighbour.
    assert_eq!(vault.input_routing(&case, &b.id).unwrap(), None);
}

#[test]
fn folders_nest_hide_their_names_and_never_take_cases_with_them() {
    let (dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    let top = vault.create_folder(None, "משפחת-כהן-תיקייה").unwrap();
    let sub = vault.create_folder(Some(&top.id), "2026").unwrap();
    vault.move_case(&case, Some(&sub.id)).unwrap();
    assert!(matches!(
        vault.create_folder(Some("missing"), "x"),
        Err(VaultError::NotFound)
    ));
    assert!(matches!(
        vault.move_case(&case, Some("missing")),
        Err(VaultError::NotFound)
    ));
    // No folder inside itself, directly or through a subfolder.
    assert!(matches!(
        vault.move_folder(&top.id, Some(&sub.id)),
        Err(VaultError::Refused(_))
    ));
    assert!(matches!(
        vault.move_folder(&top.id, Some(&top.id)),
        Err(VaultError::Refused(_))
    ));
    vault.rename_folder(&sub.id, "שנת 2026").unwrap();

    drop(vault);
    assert!(!contains(&all_bytes(dir.path()), "משפחת-כהן-תיקייה"));
    let mut vault = Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    let names: Vec<String> = vault
        .folders()
        .unwrap()
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert_eq!(names, ["משפחת-כהן-תיקייה", "שנת 2026"]);
    assert_eq!(
        vault.list_cases().unwrap()[0].folder_id.as_deref(),
        Some(sub.id.as_str())
    );

    // Deleting a folder moves what is inside one level up.
    vault.delete_folder(&sub.id).unwrap();
    assert_eq!(
        vault.list_cases().unwrap()[0].folder_id.as_deref(),
        Some(top.id.as_str())
    );
    vault.delete_folder(&top.id).unwrap();
    assert_eq!(vault.list_cases().unwrap()[0].folder_id, None);
    assert!(vault.folders().unwrap().is_empty());
}

#[test]
fn the_recycle_bin_keeps_a_case_until_it_is_restored_or_erased() {
    let (_dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    let folder = vault.create_folder(None, "תיקייה").unwrap();
    vault.move_case(&case, Some(&folder.id)).unwrap();
    vault.trash_case(&case).unwrap();
    assert!(vault.list_cases().unwrap().is_empty());
    let trash = vault.list_trash().unwrap();
    assert_eq!(trash.len(), 1);
    assert!(trash[0].deleted_at.is_some());
    // Still readable: nothing is erased while it waits in the bin.
    assert!(!vault.identities(&case).unwrap().is_empty());
    assert!(vault.trashed_before(i64::MAX).unwrap().contains(&case));
    assert!(vault.trashed_before(0).unwrap().is_empty());

    // Its folder was deleted meanwhile: it comes back to the top level.
    vault.delete_folder(&folder.id).unwrap();
    vault.restore_case(&case).unwrap();
    let back = vault.list_cases().unwrap();
    assert_eq!((back.len(), back[0].folder_id.clone()), (1, None));
    assert!(vault.list_trash().unwrap().is_empty());
}

#[test]
fn the_password_can_be_checked_without_opening_the_vault_again() {
    let (dir, _vault, _) = new_vault();
    assert!(Vault::verify_password(dir.path(), PASSWORD).is_ok());
    assert!(matches!(
        Vault::verify_password(dir.path(), "ניחוש ארוך אבל שגוי"),
        Err(VaultError::WrongSecret)
    ));
}

#[test]
fn a_backup_restores_on_a_new_computer_with_the_password_or_the_recovery_kit() {
    let (dir, mut vault, recovery) = new_vault();
    let case = noam(&mut vault);
    let other = vault
        .create_case(&CaseMeta {
            code: "TEST-0002".into(),
            ..CaseMeta::default()
        })
        .unwrap();
    vault.trash_case(&other).unwrap();
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("backup.vaultbak");
    let info = vault.write_backup(&dest).unwrap();
    let bytes = fs::read(&dest).unwrap();
    assert_eq!(info.bytes, bytes.len() as u64);
    // Its date and vault can be read before the password is asked for.
    let peek = dv_vault::peek_backup(&bytes).unwrap();
    assert_eq!(
        (peek.created_at, peek.vault_id.as_str()),
        (info.created_at, vault.vault_id())
    );
    // Nothing readable in the backup file, and no scratch left next to the vault.
    for needle in ["נועם", "מיכל", "מתקשה", "TEST-0001", "SQLite format"] {
        assert!(
            !contains(&bytes, needle),
            "{needle} is readable in the backup"
        );
    }
    let leftovers: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with('.'))
        .collect();
    assert!(leftovers.is_empty());
    assert_eq!(
        vault.audit_entries(1).unwrap()[0].event,
        AuditEvent::BackupWritten.as_str()
    );

    for secret in [Secret::Password(PASSWORD), Secret::Recovery(&recovery)] {
        let target = tempfile::tempdir().unwrap();
        let (restored, check) = Vault::restore_backup(&bytes, target.path(), secret).unwrap();
        assert_eq!(check.cases, 2);
        assert!(check.integrity_ok);
        assert_eq!(check.created_at, info.created_at);
        assert_eq!(restored.list_cases().unwrap()[0].id, case);
        assert_eq!(restored.list_trash().unwrap()[0].id, other);
        let who = restored.identities(&case).unwrap();
        assert!(who.iter().any(|i| i.value == "נועם"));
        assert_eq!(
            restored.audit_entries(1).unwrap()[0].event,
            AuditEvent::Restored.as_str()
        );
        drop(restored);
        // The restored vault is a normal vault from now on.
        let reopened = Vault::unlock_with_password(target.path(), PASSWORD).unwrap();
        assert!(reopened.integrity().header_ok && reopened.integrity().audit_ok);
    }
}

#[test]
fn a_backup_opens_only_with_the_right_secret_and_unchanged() {
    let (_dir, mut vault, _) = new_vault();
    noam(&mut vault);
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("backup.vaultbak");
    vault.write_backup(&dest).unwrap();
    let bytes = fs::read(&dest).unwrap();

    let target = tempfile::tempdir().unwrap();
    assert!(matches!(
        Vault::restore_backup(
            &bytes,
            target.path(),
            Secret::Password("ניחוש ארוך אבל שגוי")
        ),
        Err(VaultError::WrongSecret)
    ));
    // One changed byte in the sealed part, or a changed backup time: it does not open.
    let mut flipped = bytes.clone();
    let last = flipped.len() - 1;
    flipped[last] ^= 1;
    assert!(Vault::restore_backup(&flipped, target.path(), Secret::Password(PASSWORD)).is_err());
    let header_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let mut retimed = bytes.clone();
    retimed[12 + header_len] ^= 1;
    assert!(Vault::restore_backup(&retimed, target.path(), Secret::Password(PASSWORD)).is_err());
    // A header swapped in from another vault (same password): it does not open either.
    let (_other_dir, mut other, _) = new_vault();
    let other_dest = out.path().join("other.vaultbak");
    other.write_backup(&other_dest).unwrap();
    let other_bytes = fs::read(&other_dest).unwrap();
    let other_len = u32::from_le_bytes(other_bytes[8..12].try_into().unwrap()) as usize;
    let mut swapped = other_bytes[..12 + other_len].to_vec();
    swapped.extend_from_slice(&bytes[12 + header_len..]);
    assert!(Vault::restore_backup(&swapped, target.path(), Secret::Password(PASSWORD)).is_err());
    assert!(
        Vault::restore_backup(b"not a backup", target.path(), Secret::Password(PASSWORD)).is_err()
    );
    // Failed attempts leave nothing behind.
    assert_eq!(fs::read_dir(target.path()).unwrap().count(), 0);
}

#[test]
fn restoring_never_overwrites_a_vault() {
    let (dir, mut vault, _) = new_vault();
    noam(&mut vault);
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("backup.vaultbak");
    vault.write_backup(&dest).unwrap();
    let bytes = fs::read(&dest).unwrap();
    assert!(matches!(
        Vault::restore_backup(&bytes, dir.path(), Secret::Password(PASSWORD)),
        Err(VaultError::AlreadyExists)
    ));
}

/// D-124: a restore cut short by a power cut leaves a header next to databases that never
/// reached the disk (missing, empty or zeroed). That is not a vault: it is not opened into new,
/// empty databases, and restoring again into the same folder works.
#[test]
fn a_header_without_its_databases_is_not_a_vault_and_can_be_restored_over() {
    let (dir, mut vault, _) = new_vault();
    noam(&mut vault);
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("backup.vaultbak");
    vault.write_backup(&dest).unwrap();
    let bytes = fs::read(&dest).unwrap();
    let header = fs::read(dir.path().join("vault.header")).unwrap();

    let target = tempfile::tempdir().unwrap();
    let t = target.path();
    fs::write(t.join("vault.header"), &header).unwrap();
    assert!(!Vault::exists(t), "a header alone");
    fs::write(t.join("main.db"), b"").unwrap();
    fs::write(t.join("identity.db"), [0u8; 8192]).unwrap();
    fs::write(t.join("audit.db-wal"), b"").unwrap();
    fs::write(t.join("main.db-shm"), [0u8; 64]).unwrap();
    fs::create_dir(t.join(".restore-cut-short")).unwrap();
    fs::write(t.join(".restore-cut-short").join("main.db"), b"half").unwrap();
    assert!(
        !Vault::exists(t),
        "a header next to empty and zeroed databases"
    );
    assert!(matches!(
        Vault::unlock_with_password(t, PASSWORD),
        Err(VaultError::NotFound)
    ));
    assert_eq!(
        fs::read(t.join("main.db")).unwrap().len(),
        0,
        "not opened into a new one"
    );

    let (restored, check) = Vault::restore_backup(&bytes, t, Secret::Password(PASSWORD)).unwrap();
    assert_eq!(check.cases, 1);
    assert!(check.integrity_ok);
    drop(restored);
    assert!(Vault::exists(t));
    let leftovers: Vec<_> = fs::read_dir(t)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with('.'))
        .collect();
    assert!(leftovers.is_empty(), "no staging folder is left");
    let reopened = Vault::unlock_with_password(t, PASSWORD).unwrap();
    assert!(reopened.integrity().header_ok && reopened.integrity().audit_ok);
    assert_eq!(reopened.list_cases().unwrap().len(), 1);
}

/// D-124: cut short after the databases were moved in and before the header: no header, so no
/// vault, and the restore runs again over them.
#[test]
fn databases_without_a_header_are_restored_over() {
    let (_dir, mut vault, _) = new_vault();
    noam(&mut vault);
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("backup.vaultbak");
    vault.write_backup(&dest).unwrap();
    let bytes = fs::read(&dest).unwrap();

    let target = tempfile::tempdir().unwrap();
    let t = target.path();
    drop(Vault::restore_backup(&bytes, t, Secret::Password(PASSWORD)).unwrap());
    fs::remove_file(t.join("vault.header")).unwrap();
    assert!(!Vault::exists(t));
    let (restored, check) = Vault::restore_backup(&bytes, t, Secret::Password(PASSWORD)).unwrap();
    assert_eq!(check.cases, 1);
    assert!(restored.integrity().header_ok && restored.integrity().audit_ok);
}

/// D-124: a setup over what a cut-short restore or setup left. A header next to zeroed or
/// empty databases is cleared and the new vault opens; databases that hold data without a
/// header are refused, and nothing is written next to them.
#[test]
fn a_new_vault_clears_empty_leftovers_and_refuses_databases_without_a_header() {
    let target = tempfile::tempdir().unwrap();
    let t = target.path();
    fs::write(t.join("vault.header"), b"{\"format\": 1}").unwrap();
    fs::write(t.join("main.db"), [0u8; 8192]).unwrap();
    fs::write(t.join("identity.db"), b"").unwrap();
    fs::write(t.join("audit.db-wal"), [0u8; 32]).unwrap();
    fs::write(t.join("main.db-shm"), [0u8; 64]).unwrap();
    assert!(!Vault::exists(t));
    let created = Vault::create(t, PASSWORD, Argon2Params::TEST).unwrap();
    drop(created);
    let reopened = Vault::unlock_with_password(t, PASSWORD).unwrap();
    assert!(reopened.integrity().header_ok && reopened.integrity().audit_ok);
    drop(reopened);

    // Cut between the databases and the header: only a restore goes there.
    let (_dir, mut vault, _) = new_vault();
    noam(&mut vault);
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("backup.vaultbak");
    vault.write_backup(&dest).unwrap();
    let bytes = fs::read(&dest).unwrap();
    let cut = tempfile::tempdir().unwrap();
    let c = cut.path();
    drop(Vault::restore_backup(&bytes, c, Secret::Password(PASSWORD)).unwrap());
    fs::remove_file(c.join("vault.header")).unwrap();
    let main = fs::read(c.join("main.db")).unwrap();
    assert!(Vault::has_databases_without_header(c));
    assert!(matches!(
        Vault::create(c, "סיסמה אחרת וארוכה מאוד", Argon2Params::TEST),
        Err(VaultError::Refused(_))
    ));
    assert!(!c.join("vault.header").exists());
    assert_eq!(fs::read(c.join("main.db")).unwrap(), main);
    assert!(!Vault::exists(c));
    drop(Vault::restore_backup(&bytes, c, Secret::Password(PASSWORD)).unwrap());
    assert!(!Vault::has_databases_without_header(c));
}

/// A database that cannot be read counts as holding data: a vault is never taken for an empty
/// folder because a file was locked or unreadable (fail-closed).
#[cfg(unix)]
#[test]
fn an_unreadable_database_still_counts_as_a_vault() {
    let target = tempfile::tempdir().unwrap();
    let t = target.path();
    fs::write(t.join("vault.header"), b"{}").unwrap();
    fs::create_dir(t.join("main.db")).unwrap();
    // A folder in place of the file: opening it works, reading it fails.
    assert!(Vault::exists(t));
}

#[test]
fn the_restore_drill_checks_a_backup_without_touching_the_vault() {
    let (dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("backup.vaultbak");
    vault.write_backup(&dest).unwrap();
    let bytes = fs::read(&dest).unwrap();
    // Work goes on after the backup.
    vault.trash_case(&case).unwrap();

    let check = vault
        .check_backup(&bytes, Secret::Password(PASSWORD))
        .unwrap();
    assert_eq!(check.cases, 1);
    assert!(check.integrity_ok);
    assert!(
        vault.list_cases().unwrap().is_empty(),
        "the live vault is untouched"
    );
    assert_eq!(
        vault.audit_entries(1).unwrap()[0].event,
        AuditEvent::BackupChecked.as_str()
    );
    let names: Vec<String> = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.iter().all(|n| !n.starts_with('.')), "{names:?}");
    assert!(vault
        .check_backup(&bytes, Secret::Password("ניחוש ארוך אבל שגוי"))
        .is_err());
}

#[test]
fn a_backup_just_written_is_read_back_and_opened_without_the_password() {
    let (dir, mut vault, _) = new_vault();
    noam(&mut vault);
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("backup.vaultbak");
    vault.write_backup(&dest).unwrap();

    let check = vault.verify_backup_file(&dest).unwrap();
    assert_eq!(check.cases, 1);
    assert!(check.integrity_ok);
    assert_eq!(
        vault.audit_entries(1).unwrap()[0].event,
        AuditEvent::BackupChecked.as_str()
    );
    let names: Vec<String> = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        names.iter().all(|n| !n.starts_with('.')),
        "no scratch left: {names:?}"
    );

    // One changed byte on the disk, and the backup does not count.
    let mut bytes = fs::read(&dest).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&dest, &bytes).unwrap();
    assert!(vault.verify_backup_file(&dest).is_err());

    // Another vault's backup is not this vault's backup.
    let (_other_dir, mut other, _) = new_vault();
    let theirs = out.path().join("theirs.vaultbak");
    other.write_backup(&theirs).unwrap();
    assert!(matches!(
        vault.verify_backup_file(&theirs),
        Err(VaultError::Integrity(_))
    ));
}

/// A vault bound to this computer whose kept (unbound) password slot does not match the live
/// one (a password change cut short), opened with the recovery kit: no backup is written, the
/// refusal says why (`BackupSlotStale`), and an opening with the password makes the slot again.
#[test]
fn a_bound_vault_opened_with_the_kit_says_why_it_cannot_back_up_until_a_password_unlock() {
    let dir = tempfile::tempdir().unwrap();
    let computer = dv_vault::crypto::Key32::random().unwrap();
    let created =
        Vault::create_here(dir.path(), PASSWORD, Argon2Params::TEST, Some(&computer)).unwrap();
    let recovery = created.recovery_key.to_string();
    let mut vault = created.vault;
    noam(&mut vault);
    assert!(vault.password_bound());
    // The kept slot of another password (the shape `keep_backup_slot` writes).
    let stale = serde_json::json!({
        "kind": "password",
        "salt": "11".repeat(32),
        "params": {"m_kib": 64, "t": 1, "p": 1},
        "wrapped_mk": "00"
    });
    vault
        .set_secret("password_slot_for_backups", &stale.to_string())
        .unwrap();
    vault.lock().unwrap();

    let mut by_kit = Vault::unlock_with_recovery(dir.path(), &recovery).unwrap();
    assert!(matches!(
        by_kit.begin_backup(),
        Err(VaultError::BackupSlotStale)
    ));
    drop(by_kit);

    let mut by_pw =
        Vault::unlock_with_password_here(dir.path(), PASSWORD, Some(&computer)).unwrap();
    let out = tempfile::tempdir().unwrap();
    let done = by_pw
        .begin_backup()
        .unwrap()
        .write(&out.path().join("b.vaultbak"))
        .unwrap()
        .verify()
        .unwrap();
    assert_eq!(done.cases, 1);
}

#[test]
fn scratch_folders_left_by_a_crash_are_removed_at_unlock() {
    let (dir, vault, _) = new_vault();
    drop(vault);
    let stale = dir.path().join(".backup-0123");
    fs::create_dir(&stale).unwrap();
    fs::write(stale.join("main.db"), b"encrypted copy").unwrap();
    // Left by a crash yesterday.
    set_dir_modified(
        &stale,
        std::time::SystemTime::now() - std::time::Duration::from_secs(86_400),
    );
    let _vault = Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    assert!(!stale.exists());
}

/// Give a folder an older modification time. A folder's handle is opened with backup
/// semantics on Windows (a plain open of a folder is refused there).
fn set_dir_modified(dir: &std::path::Path, when: std::time::SystemTime) {
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        // Setting a time needs write access to the folder's attributes.
        options.write(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
    }
    options.open(dir).unwrap().set_modified(when).unwrap();
}

/// A backup job that is still pending when the vault is opened again (the computer slept
/// mid-export, the vault locked, she unlocked) keeps its scratch folder and finishes: only a
/// folder old enough to be a crash's is removed at an opening.
#[test]
fn a_backup_job_pending_across_a_lock_and_unlock_still_finishes() {
    let (dir, mut vault, _) = new_vault();
    noam(&mut vault);
    let job = vault.begin_backup().unwrap();
    let scratch: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(".backup-"))
        .collect();
    assert_eq!(scratch.len(), 1);
    vault.lock().unwrap();
    let reopened = Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    assert!(
        scratch[0].path().exists(),
        "the pending job's folder is left alone"
    );
    let out = tempfile::tempdir().unwrap();
    let done = job
        .write(&out.path().join("b.vaultbak"))
        .unwrap()
        .verify()
        .unwrap();
    assert_eq!(done.cases, 1);
    assert!(
        !scratch[0].path().exists(),
        "the job removed its own folder"
    );
    drop(reopened);
}

#[test]
fn the_log_reads_in_pages_and_its_chain_is_checked_on_demand() {
    let (_dir, mut vault, _) = new_vault();
    noam(&mut vault);
    noam(&mut vault);
    let all = vault.audit_entries(1000).unwrap();
    let first = vault.audit_page(None, 3).unwrap();
    let rest = vault.audit_page(Some(first[2].seq), 1000).unwrap();
    assert_eq!(first.len() + rest.len(), all.len());
    assert!(first
        .iter()
        .chain(&rest)
        .map(|e| e.seq)
        .eq(all.iter().map(|e| e.seq)));
    assert!(vault.audit_intact().unwrap());
}

#[test]
fn consultations_are_sealed_and_go_with_their_case() {
    let (dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    let general = vault
        .save_consultation(None, None, r#"[{"text":"שאלה כללית על WISC"}]"#)
        .unwrap();
    let about = vault
        .save_consultation(None, Some(&case), r#"[{"text":"נועם מתקשה במעברים"}]"#)
        .unwrap();
    // Saving again replaces the turns; it cannot move a conversation to another case.
    vault
        .save_consultation(Some(&about), Some(&case), r#"[{"text":"נועם, המשך"}]"#)
        .unwrap();
    let all = vault.consultations().unwrap();
    assert_eq!(all.len(), 2);
    assert!(all
        .iter()
        .any(|c| c.id == about && c.turns_json.contains("המשך")));
    drop(vault);
    let bytes = all_bytes(dir.path());
    assert!(!contains(&bytes, "WISC") && !contains(&bytes, "מתקשה"));

    let mut vault = Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    vault.trash_case(&case).unwrap();
    assert_eq!(
        vault.consultations().unwrap().len(),
        1,
        "hidden while in the bin"
    );
    vault.restore_case(&case).unwrap();
    vault.delete_case(&case).unwrap();
    let left = vault.consultations().unwrap();
    assert_eq!((left.len(), left[0].id.as_str()), (1, general.as_str()));
    vault.delete_consultation(&general).unwrap();
    assert!(vault.consultations().unwrap().is_empty());
}

#[test]
fn style_sources_and_profiles_are_sealed_versioned_and_erasable() {
    let (dir, mut vault, _) = new_vault();
    let a = vault
        .save_style_source(None, r#"{"text":"[ילד] מגיב היטב לתיווך של המבוגר"}"#)
        .unwrap();
    let b = vault
        .save_style_source(None, r#"{"text":"ניכר קושי בוויסות"}"#)
        .unwrap();
    assert_eq!(vault.style_sources().unwrap().len(), 2);
    vault
        .save_style_source(Some(&a), r#"{"text":"גרסה מעודכנת"}"#)
        .unwrap();
    assert!(vault
        .style_source(&a)
        .unwrap()
        .unwrap()
        .json
        .contains("מעודכנת"));
    assert!(matches!(
        vault.save_style_source(Some("missing"), "{}"),
        Err(VaultError::NotFound)
    ));

    let (_, v1) = vault
        .add_style_profile("active", r#"{"items":["אחד"]}"#)
        .unwrap();
    let (_, v2) = vault
        .add_style_profile("draft", r#"{"items":["טיוטה"]}"#)
        .unwrap();
    let (_, v3) = vault
        .add_style_profile("active", r#"{"items":["שלוש"]}"#)
        .unwrap();
    assert_eq!((v1, v2, v3), (1, 2, 3));
    let profiles = vault.style_profiles().unwrap();
    assert_eq!(profiles[0].version, 3, "newest first");
    assert_eq!(
        profiles.iter().filter(|p| p.status == "active").count(),
        1,
        "approving a version retires the one before"
    );
    assert!(vault.add_style_profile("weird", "{}").is_err());
    vault.delete_style_drafts().unwrap();
    assert!(vault
        .style_profiles()
        .unwrap()
        .iter()
        .all(|p| p.status != "draft"));

    vault
        .save_style_learning(r#"{"pairs":[["מראה","מפגין",3]]}"#)
        .unwrap();
    vault
        .save_style_learning(r#"{"pairs":[["מראה","מפגין",4]]}"#)
        .unwrap();
    assert!(vault.style_learning().unwrap().unwrap().contains('4'));

    vault.delete_style_source(&b).unwrap();
    assert_eq!(vault.style_sources().unwrap().len(), 1);
    assert!(matches!(
        vault.delete_style_source(&b),
        Err(VaultError::NotFound)
    ));
    let events: Vec<String> = vault
        .audit_entries(50)
        .unwrap()
        .into_iter()
        .map(|e| e.event)
        .collect();
    for e in [
        "style_source_added",
        "style_source_deleted",
        "style_profile_approved",
    ] {
        assert!(events.iter().any(|x| x == e), "{e} is in the log");
    }
    vault.reset_style().unwrap();
    assert!(vault.style_profiles().unwrap().is_empty());
    assert!(vault.style_learning().unwrap().is_none());
    vault.lock().unwrap();

    let bytes = all_bytes(dir.path());
    for secret in ["מגיב היטב לתיווך", "גרסה מעודכנת", "מפגין", "שלוש"]
    {
        assert!(
            !contains(&bytes, secret),
            "{secret} found in plaintext on disk"
        );
    }
}

#[test]
fn the_kept_file_is_the_backup_as_read_back_from_the_disk() {
    let (_dir, mut vault, _) = new_vault();
    noam(&mut vault);
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("kept.vaultbak");
    let (done, kept) = vault
        .begin_backup()
        .unwrap()
        .write(&dest)
        .unwrap()
        .verify_keeping_file()
        .unwrap();
    assert_eq!(kept, fs::read(&dest).unwrap());
    assert_eq!(u64::try_from(kept.len()).unwrap(), done.info.bytes);
    assert_eq!(
        dv_vault::peek_backup(&kept).unwrap().created_at,
        done.info.created_at
    );
}

#[test]
fn a_backup_job_is_written_and_checked_away_from_the_vault() {
    let (_dir, mut vault, _) = new_vault();
    noam(&mut vault);
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("job.vaultbak");
    let job = vault.begin_backup().unwrap();
    // The vault keeps working while the job writes (it holds no borrow of the vault).
    let worker = std::thread::spawn(move || job.write(&dest).unwrap().verify());
    noam(&mut vault);
    let done = worker.join().unwrap().unwrap();
    assert_eq!(
        done.cases, 1,
        "the snapshot's own count, not the vault's later one"
    );
    vault.finish_backup(&done).unwrap();
    let events: Vec<String> = vault
        .audit_entries(2)
        .unwrap()
        .into_iter()
        .map(|e| e.event)
        .collect();
    assert!(events.contains(&AuditEvent::BackupWritten.as_str().to_owned()));
    assert!(events.contains(&AuditEvent::BackupChecked.as_str().to_owned()));

    // A file changed on the disk between writing and reading back does not count.
    let dest = out.path().join("changed.vaultbak");
    let written = vault.begin_backup().unwrap().write(&dest).unwrap();
    let mut bytes = fs::read(&dest).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&dest, &bytes).unwrap();
    assert!(written.verify().is_err());

    // Written under a `.part` name first: one that fails its check never takes the backup's
    // name, and an earlier good backup of that name stays as it was.
    let dest = out.path().join("kept.vaultbak");
    vault
        .begin_backup()
        .unwrap()
        .write_part(&dest)
        .unwrap()
        .verify()
        .unwrap();
    let good = fs::read(&dest).unwrap();
    let part = out.path().join("kept.vaultbak.part");
    assert!(!part.exists());
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let written = vault.begin_backup().unwrap().write_part(&dest).unwrap();
    let mut bytes = fs::read(&part).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    fs::write(&part, &bytes).unwrap();
    assert!(written.verify().is_err());
    assert!(!part.exists());
    assert_eq!(fs::read(&dest).unwrap(), good);

    // Another backup in its place is not this one.
    let dest = out.path().join("swapped.vaultbak");
    let first = vault.begin_backup().unwrap().write(&dest).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let second = vault.begin_backup().unwrap().write(&dest).unwrap();
    assert!(first.verify().is_err());
    assert!(second.verify().is_ok());
}

/// The snapshot is taken in a moment and exported in the job (F2): a job dropped before it is
/// written (the vault locked) leaves no scratch folder, and one written later holds the vault
/// as it was when it began.
#[test]
fn a_backup_snapshot_is_exported_away_from_the_vault() {
    let (dir, mut vault, _) = new_vault();
    noam(&mut vault);
    let scratch = |d: &std::path::Path| {
        fs::read_dir(d)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".backup-"))
            .count()
    };
    let dropped = vault.begin_backup().unwrap();
    assert_eq!(scratch(dir.path()), 1);
    drop(dropped);
    assert_eq!(scratch(dir.path()), 0, "nothing left behind");

    let job = vault.begin_backup().unwrap();
    // Two more cases after the snapshot began, before it is exported.
    noam(&mut vault);
    noam(&mut vault);
    let out = tempfile::tempdir().unwrap();
    let done = job
        .write(&out.path().join("b.vaultbak"))
        .unwrap()
        .verify()
        .unwrap();
    assert_eq!(done.cases, 1);
    assert_eq!(scratch(dir.path()), 0);
}

#[test]
fn a_restore_drill_runs_without_the_vault_and_is_logged_after() {
    let (dir, mut vault, _) = new_vault();
    noam(&mut vault);
    let out = tempfile::tempdir().unwrap();
    let dest = out.path().join("b.vaultbak");
    vault.write_backup(&dest).unwrap();
    let bytes = fs::read(&dest).unwrap();
    let check = dv_vault::drill_backup(dir.path(), &bytes, Secret::Password(PASSWORD)).unwrap();
    assert_eq!(check.cases, 1);
    assert!(matches!(
        dv_vault::drill_backup(dir.path(), &bytes, Secret::Password("ניחוש ארוך אבל שגוי")),
        Err(VaultError::WrongSecret)
    ));
    vault.record_drill(&check).unwrap();
    assert_eq!(
        vault.audit_entries(1).unwrap()[0].event,
        AuditEvent::BackupChecked.as_str()
    );
}

#[test]
fn a_new_slot_is_made_away_from_the_vault_and_applies_only_where_it_was_made() {
    let (dir, mut vault, _) = new_vault();
    let header = vault.header_copy();
    let new_password = "סיסמה חדשה וארוכה מאוד";
    // A wrong proof makes no slot.
    assert!(matches!(
        dv_vault::NewSlot::password(
            &header,
            Secret::Password("ניחוש ארוך אבל שגוי"),
            new_password,
            Argon2Params::TEST
        ),
        Err(VaultError::WrongSecret)
    ));
    let slot = dv_vault::NewSlot::password(
        &header,
        Secret::Password(PASSWORD),
        new_password,
        Argon2Params::TEST,
    )
    .unwrap();
    // Made for this vault: another vault refuses it.
    let (_other_dir, mut other, _) = new_vault();
    let stale = dv_vault::NewSlot::password(
        &header,
        Secret::Password(PASSWORD),
        "עוד סיסמה חדשה וארוכה",
        Argon2Params::TEST,
    )
    .unwrap();
    assert!(matches!(
        other.apply_slot(stale),
        Err(VaultError::Integrity(_))
    ));

    vault.apply_slot(slot).unwrap();
    assert_eq!(
        vault.audit_entries(1).unwrap()[0].event,
        AuditEvent::PasswordChanged.as_str()
    );
    // A second slot made from the old header no longer applies: the slot changed since.
    let late = dv_vault::NewSlot::password(
        &header,
        Secret::Password(PASSWORD),
        "עוד סיסמה חדשה וארוכה",
        Argon2Params::TEST,
    )
    .unwrap();
    assert!(matches!(
        vault.apply_slot(late),
        Err(VaultError::Integrity(_))
    ));
    drop(vault);
    assert!(Vault::unlock_with_password(dir.path(), PASSWORD).is_err());
    let mut vault = Vault::unlock_with_password(dir.path(), new_password).unwrap();

    let (kit_slot, kit) =
        dv_vault::NewSlot::recovery(&vault.header_copy(), Secret::Password(new_password)).unwrap();
    vault.apply_slot(kit_slot).unwrap();
    assert!(vault.check_recovery_key(&kit));
}

#[test]
fn header_writes_at_the_same_time_never_mix_and_leave_no_temp_file() {
    // Two openings or two password changes at once used to fill the same temp file (F5).
    const THREADS: usize = 8;
    let dir = tempfile::tempdir().unwrap();
    let created = Vault::create(dir.path(), PASSWORD, Argon2Params::TEST).unwrap();
    created.vault.lock().unwrap();
    let header = dv_vault::VaultHeader::read(dir.path()).unwrap();
    let barrier = std::sync::Barrier::new(THREADS);
    std::thread::scope(|s| {
        for _ in 0..THREADS {
            s.spawn(|| {
                barrier.wait();
                for _ in 0..25 {
                    header.write(dir.path()).unwrap();
                }
            });
        }
    });
    dv_vault::VaultHeader::read(dir.path()).unwrap();
    Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    let left: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn the_mask_book_is_sealed_keeps_each_tag_and_goes_with_the_case() {
    let (dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    let entry = |tag: &str, original: &str| dv_domain::MaskEntry {
        tag: tag.into(),
        kind: "כתובת".into(),
        original: original.into(),
    };
    vault
        .add_masks(
            &case,
            &[
                entry("[כתובת_1]", "רחוב הדקלים 12"),
                entry("[כתובת_2]", "שדרות הנרקיסים 7"),
            ],
        )
        .unwrap();
    // A tag once given keeps its words.
    vault
        .add_masks(&case, &[entry("[כתובת_1]", "משהו אחר")])
        .unwrap();
    let book = vault.masks(&case).unwrap();
    assert_eq!(
        book,
        [
            entry("[כתובת_1]", "רחוב הדקלים 12"),
            entry("[כתובת_2]", "שדרות הנרקיסים 7")
        ]
    );
    drop(vault);
    let bytes = all_bytes(dir.path());
    assert!(!contains(&bytes, "הדקלים") && !contains(&bytes, "הנרקיסים"));
    let mut vault = Vault::unlock_with_password(dir.path(), PASSWORD).unwrap();
    assert_eq!(vault.masks(&case).unwrap().len(), 2);
    vault.delete_case(&case).unwrap();
    assert!(matches!(vault.masks(&case), Err(VaultError::NotFound)));
}

/// The password's key derivation wipes its working memory (the `zeroize` feature of argon2):
/// without it, the blocks and the initial hash stay in freed memory after every opening, and
/// a memory dump lets a guess be checked without the memory-hard work.
#[test]
fn the_key_derivation_is_built_to_wipe_its_memory() {
    let manifest = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    let argon2 = manifest
        .lines()
        .find(|l| l.starts_with("argon2 ="))
        .expect("the argon2 dependency");
    assert!(argon2.contains("\"zeroize\""), "{argon2}");
}

/// SQLite reads a file name that starts with `file:` as a URI (`?mode=memory`, `?vfs=`,
/// `?key=`…) when the connection allows it. The vault opens its databases, and attaches the
/// backup target, by plain path only: a folder named like a URI is a folder. Windows forbids
/// `:` and `?` in a name, so there is no such folder there.
#[cfg(not(windows))]
#[test]
fn a_folder_named_like_a_sqlite_uri_is_a_plain_folder() {
    let tmp = tempfile::tempdir().unwrap();
    // The only way such a name reaches SQLite at the start of the path is a relative one.
    let was = std::env::current_dir().unwrap();
    std::env::set_current_dir(tmp.path()).unwrap();
    let result = std::panic::catch_unwind(|| {
        let dir = std::path::Path::new("file:x?mode=memory");
        fs::create_dir(dir).unwrap();
        let created = Vault::create(dir, PASSWORD, Argon2Params::TEST).unwrap();
        let mut vault = created.vault;
        let case = noam(&mut vault);
        let dest = dir.join("copy.vaultbak");
        vault.write_backup(&dest).unwrap();
        vault.lock().unwrap();
        // The databases are files in that folder (not memory, not a file named "x").
        let main = tmp.path().join("file:x?mode=memory").join("main.db");
        assert!(main.is_file(), "{main:?}");
        assert!(fs::metadata(&main).unwrap().len() > 0);
        assert!(!tmp.path().join("x").exists());
        assert!(tmp
            .path()
            .join("file:x?mode=memory/copy.vaultbak")
            .is_file());
        let vault = Vault::unlock_with_password(dir, PASSWORD).unwrap();
        assert!(vault.list_cases().unwrap().iter().any(|c| c.id == case));
    });
    std::env::set_current_dir(was).unwrap();
    result.unwrap();
}

/// Changing a person's role in the case details changes that person: one row, with the new
/// role and a tag of the new role, not a second person next to the first (whose old tag would
/// go on hiding the name).
#[test]
fn changing_a_role_keeps_one_person_not_two() {
    let (_dir, mut vault, _) = new_vault();
    let case = noam(&mut vault);
    let before = vault.identities(&case).unwrap();
    let teacher = before.iter().find(|i| i.role == Role::Teacher).unwrap();
    assert_eq!(teacher.tag, "[גננת]");
    let edit: Vec<IdentityInput> = before
        .iter()
        .map(|i| IdentityInput {
            id: Some(i.id.clone()),
            role: if i.id == teacher.id {
                Role::Relative
            } else {
                i.role
            },
            value: i.value.clone(),
            aliases: i.aliases.clone(),
        })
        .collect();
    let after = vault.set_identities(&case, &edit).unwrap();
    assert_eq!(after.len(), before.len(), "{after:?}");
    let michal: Vec<_> = after.iter().filter(|i| i.value == "מיכל").collect();
    assert_eq!(michal.len(), 1, "{michal:?}");
    assert_eq!(michal[0].role, Role::Relative);
    assert_eq!(michal[0].tag, "[קרוב_משפחה_1]");
    assert_eq!(michal[0].id, teacher.id, "the same person");
    assert!(!after.iter().any(|i| i.tag == "[גננת]"), "{after:?}");
    // And back again: still one row.
    let back: Vec<IdentityInput> = after
        .iter()
        .map(|i| IdentityInput {
            id: Some(i.id.clone()),
            role: if i.id == teacher.id {
                Role::Teacher
            } else {
                i.role
            },
            value: i.value.clone(),
            aliases: i.aliases.clone(),
        })
        .collect();
    let again = vault.set_identities(&case, &back).unwrap();
    assert_eq!(again.len(), before.len(), "{again:?}");
    assert_eq!(again.iter().filter(|i| i.value == "מיכל").count(), 1);
}
