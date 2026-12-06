use serde_json::json;

use crate::mcp::test_support::{self, Answer, TestClient};

#[tokio::test]
async fn gives_a_class_with_its_parent_classes_and_methods_for_its_full_name() {
    let client = connect().await;

    let answer = search(
        &client,
        json!({ "query": "SCR_CharacterCameraHandlerComponent" }),
    )
    .await;

    answer
        .assert_ok()
        .assert_text_starts_with("## SCR_CharacterCameraHandlerComponent\n")
        .assert_text_contains(
            "Inherits from: CameraHandlerComponent > ScriptComponent > GenericComponent",
        )
        .assert_text_contains("- override void OnCameraActivate ()")
        .assert_text_contains("- bool CanUseOverlayCameraFOV ()")
        .assert_text_contains("- static void SetOverlayCameraFOV (float fov)");
}

#[tokio::test]
async fn gives_the_page_of_each_class_that_has_the_full_name() {
    let client = connect().await;

    let answer = search(&client, json!({ "query": "RplComponent" })).await;

    answer
        .assert_ok()
        .assert_text_starts_with("## RplComponent\nEnfusion engine class")
        .assert_text_contains("## RplComponent\nArma Reforger class")
        .assert_text_contains("GiveExt")
        .assert_text_contains("DeleteRplEntity");
}

#[tokio::test]
async fn names_the_source_in_the_list_only_for_a_class_whose_name_another_class_has() {
    let client = connect().await;

    let answer = search(
        &client,
        json!({ "query": "RplComponent", "type": "class", "limit": 50 }),
    )
    .await;

    answer
        .assert_ok()
        .assert_text_contains(". RplComponentClass (Enfusion engine class)\n")
        .assert_text_contains(". RplComponentClass (Arma Reforger class)\n")
        .assert_text_missing(". RplComponentClass (class)\n")
        .assert_text_contains(". BaseRplComponentClass (class)\n");
}

#[tokio::test]
async fn finds_the_expected_class_or_method_in_the_first_10_results_for_real_searches() {
    let searches_claude_sent_to_the_old_server: [(&str, Option<&str>, &[&str]); 12] = [
        ("SCR_BaseGameMode", None, &["## SCR_BaseGameMode\n"]),
        (
            "SCR_GroupsManagerComponent",
            None,
            &["## SCR_GroupsManagerComponent\n"],
        ),
        ("WorkshopApi", Some("class"), &["## WorkshopApi\n"]),
        (
            "GetGroupSize",
            None,
            &["SCR_GroupPreset.GetGroupSize (method)"],
        ),
        (
            "InsertStaticMarker",
            Some("method"),
            &["1. SCR_MapMarkerManagerComponent.InsertStaticMarker (method)"],
        ),
        (
            "GetPredefinedGroups",
            None,
            &["SCR_Faction.GetPredefinedGroups (method)"],
        ),
        (
            "IsFocusMode",
            None,
            &["CharacterControllerComponent.IsFocusMode (method)"],
        ),
        (
            "SetFrequency",
            Some("method"),
            &["BaseTransceiver.SetFrequency (method)"],
        ),
        (
            "SetWeaponADSInput GetWeaponADSInput",
            None,
            &[
                "CharacterControllerComponent.SetWeaponADSInput (method)",
                "CharacterControllerComponent.GetWeaponADSInput (method)",
            ],
        ),
        (
            "GetFactionLimitMap",
            None,
            &["1. SCR_MissionHeader.GetFactionLimitMap (method)"],
        ),
        (
            "CharacterFocus",
            None,
            &["SCR_CharacterFocusModeCondition (class)"],
        ),
        (
            "PlayerLimit MaxPlayers",
            None,
            &[
                "SCR_Faction.GetPlayerLimit (method)",
                "ServerConfig.GetMaxPlayers (method)",
            ],
        ),
    ];
    let client = connect().await;

    let mut misses = Vec::new();
    for (query, kind, expected) in searches_claude_sent_to_the_old_server {
        let mut arguments = json!({ "query": query });
        if let Some(kind) = kind {
            arguments["type"] = json!(kind);
        }
        let answer = search(&client, arguments).await;
        for part in expected {
            if !answer.text().contains(part) {
                misses.push(format!("{query}: expected {part} in\n{}", answer.text()));
            }
        }
    }

    assert!(misses.is_empty(), "{}", misses.join("\n\n"));
}

#[tokio::test]
async fn gives_a_method_with_the_class_that_owns_it_for_its_full_name() {
    let client = connect().await;

    let answer = search(&client, json!({ "query": "GetFocusFOVScale" })).await;

    answer
        .assert_ok()
        .assert_text_starts_with("1 class or method matches \"GetFocusFOVScale\".\n")
        .assert_text_contains(
            "1. PlayerCamera.GetFocusFOVScale (method)\n   proto external float GetFocusFOVScale (float baseFOV, float scalar)\n",
        );
}

#[tokio::test]
async fn gives_every_class_whose_name_has_a_part_of_a_name_with_the_names_that_start_with_it_first()
{
    let starts_with = [
        "CharacterCamera1stPerson",
        "CharacterCamera1stPersonBoneTransform",
        "CharacterCamera1stPersonFloat",
        "CharacterCamera1stPersonReady",
        "CharacterCamera1stPersonTurret",
        "CharacterCamera1stPersonTurretTransition",
        "CharacterCamera1stPersonUnconscious",
        "CharacterCamera1stPersonVehicle",
        "CharacterCamera1stPersonVehicleTransition",
        "CharacterCamera3rdPersonBase",
        "CharacterCamera3rdPersonClimb",
        "CharacterCamera3rdPersonCrouch",
        "CharacterCamera3rdPersonErc",
        "CharacterCamera3rdPersonFloat",
        "CharacterCamera3rdPersonProne",
        "CharacterCamera3rdPersonSitting",
        "CharacterCamera3rdPersonTurret",
        "CharacterCamera3rdPersonUnconscious",
        "CharacterCamera3rdPersonVehicle",
        "CharacterCameraADS",
        "CharacterCameraADSVehicle",
        "CharacterCameraBase",
        "CharacterCameraBinoculars",
        "CharacterCameraDebug",
        "CharacterCameraSet",
    ];
    let has_it_inside = [
        "SCR_CharacterCameraHandlerComponent",
        "SCR_CharacterCameraHandlerComponentClass",
        "SCR_CharacterCameraHandlerComponentSerializer",
    ];
    let client = connect().await;

    let answer = search(&client, json!({ "query": "CharacterCamera", "limit": 50 })).await;

    let classes: Vec<String> = results(&answer)
        .into_iter()
        .filter(|(_, kind)| kind == "class")
        .map(|(name, _)| name)
        .collect();
    let (first, last) = classes.split_at(starts_with.len().min(classes.len()));
    let mut first = first.to_vec();
    first.sort();
    let mut last = last.to_vec();
    last.sort();
    assert_eq!(first, starts_with, "{}", answer.text());
    assert_eq!(last, has_it_inside);
    answer.assert_text_contains(
        "CharacterCameraBase (class)\n   Inherits from: ScriptedCameraItem\n",
    );
}

#[tokio::test]
async fn cuts_a_long_list_at_the_limit_and_says_how_to_narrow_the_search() {
    let client = connect().await;

    let answer = search(&client, json!({ "query": "CharacterCamera" })).await;

    assert_eq!(results(&answer).len(), 10);
    answer.assert_text_starts_with(
        "50 classes and methods match \"CharacterCamera\". This list shows the first 10. \
         To narrow the search, give a longer name, or set `type` to \"class\" or \"method\". \
         To see more, set `limit` up to 50.\n",
    );
}

#[tokio::test]
async fn gives_only_classes_or_only_methods_for_that_type() {
    let client = connect().await;

    let classes = search(
        &client,
        json!({ "query": "CharacterCamera", "type": "class", "limit": 50 }),
    )
    .await;
    let methods = search(
        &client,
        json!({ "query": "CharacterCamera", "type": "method", "limit": 50 }),
    )
    .await;

    let kinds = |answer: &Answer| -> Vec<String> {
        results(answer).into_iter().map(|(_, kind)| kind).collect()
    };
    assert_eq!(kinds(&classes), vec!["class"; 28]);
    assert_eq!(kinds(&methods), vec!["method"; 22]);
}

#[tokio::test]
async fn gives_the_names_that_are_spelled_almost_the_same_when_no_name_matches() {
    let names_with_one_missing_letter = [
        ("ScriptCompnent", "ScriptComponent", "class"),
        ("GetPositon", "GetPosition", "method"),
    ];
    let client = connect().await;

    for (query, expected, kind) in names_with_one_missing_letter {
        let answer = search(&client, json!({ "query": query })).await;
        answer.assert_ok().assert_text_starts_with(format!(
                "No class or method has \"{query}\" in its name. These names are spelled almost the same."
            ));
        let found = results(&answer).into_iter().any(|(name, found_kind)| {
            found_kind == kind && name.rsplit('.').next() == Some(expected)
        });
        assert!(found, "{query}: no {kind} {expected} in {}", answer.text());
    }
}

#[tokio::test]
async fn says_what_to_try_next_when_no_name_matches_or_is_spelled_almost_the_same() {
    let client = connect().await;

    let answer = search(&client, json!({ "query": "xyz123nonexistent" })).await;

    answer.assert_ok().assert_text(
        "No class or method has \"xyz123nonexistent\" in its name, and no name is spelled almost \
         the same. Give a shorter part of the name, for example \"Camera\" for \
         \"CharacterCameraBase\". To search the wiki by words, use wiki_search.",
    );
}

#[tokio::test]
async fn asks_for_a_name_when_the_query_is_empty() {
    let client = connect().await;

    let answer = search(&client, json!({ "query": "  " })).await;

    answer.assert_error().assert_text(
        "The query is empty. Give the name or a part of the name of a class or a method, \
         for example \"SCR_BaseGameMode\" or \"GetFocusFOVScale\".",
    );
}

async fn connect() -> TestClient {
    test_support::connect(crate::api_docs::tools().unwrap()).await
}

async fn search(client: &TestClient, arguments: serde_json::Value) -> Answer {
    test_support::call(client, "api_search", arguments).await
}

fn results(answer: &Answer) -> Vec<(String, String)> {
    answer
        .text()
        .lines()
        .filter_map(|line| line.split_once(". "))
        .filter(|(number, _)| number.parse::<usize>().is_ok())
        .filter_map(|(_, rest)| rest.strip_suffix(')')?.split_once(" ("))
        .map(|(name, kind)| (name.to_owned(), kind.to_owned()))
        .collect()
}
