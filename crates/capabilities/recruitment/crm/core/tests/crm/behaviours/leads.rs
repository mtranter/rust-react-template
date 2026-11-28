use crate::driver::{Crm, Refusal};
use app_test_support::assert_json_matches;
use crm::seed;
use crm_api::events::v1::{LeadConverted, LeadOpened, LeadStageChanged, LeadWon};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_lead_opens_as_a_prospect(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    let lead = crm.open_lead(" Umbrella ").await.unwrap();
    assert_json_matches!(lead, "$.company", "Umbrella");
    assert_json_matches!(lead, "$.stage", "prospect");
    assert_eq!(crm.announced::<LeadOpened>().await.len(), 1);
    assert_eq!(
        crm.post("leads", json!({ "company": "X", "estimatedValue": -1 }))
            .await,
        Err(Refusal::invalid(["estimatedValue"]))
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_won_lead_is_converted_once_to_its_client(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    let id = seed::LEAD_ID_FIRST;
    let client = Uuid::new_v4().to_string();
    let convert = json!({ "clientId": client });

    assert_eq!(
        crm.put(format!("leads/{id}/conversion"), 1, convert.clone())
            .await,
        Err(Refusal::Conflict)
    );
    crm.put(
        format!("leads/{id}/stage"),
        1,
        json!({ "stage": "proposal" }),
    )
    .await
    .unwrap();
    let won = crm
        .put(format!("leads/{id}/stage"), 2, json!({ "stage": "won" }))
        .await
        .unwrap();
    assert_json_matches!(won, "$.stage", "won");
    let converted = crm
        .put(format!("leads/{id}/conversion"), 3, convert.clone())
        .await
        .unwrap();
    assert_json_matches!(converted, "$.clientId", client.as_str());
    assert_eq!(
        crm.put(format!("leads/{id}/conversion"), 4, convert).await,
        Err(Refusal::Conflict)
    );
    assert_eq!(crm.announced::<LeadStageChanged>().await.len(), 1);
    assert_eq!(crm.announced::<LeadWon>().await.len(), 1);
    assert_eq!(crm.announced::<LeadConverted>().await.len(), 1);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn the_pipeline_is_filtered_by_stage(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    let at_meeting = crm.list("leads", &[("stage", "meeting")]).await.unwrap();
    assert_eq!(at_meeting.ids(), [seed::LEAD_ID_SECOND.to_string()]);
    let by_value = crm
        .list("leads", &[("sort", "-estimatedValue")])
        .await
        .unwrap();
    assert_eq!(
        by_value.ids(),
        [
            seed::LEAD_ID_FIRST.to_string(),
            seed::LEAD_ID_SECOND.to_string()
        ]
    );
    assert_eq!(
        crm.put(
            format!("leads/{}/stage", seed::LEAD_ID_SECOND),
            1,
            json!({ "stage": "meeting" })
        )
        .await,
        Err(Refusal::invalid(["stage"]))
    );
}
