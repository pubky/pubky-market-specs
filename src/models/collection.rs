use crate::{
    models::marketplace::{
        validate_base_record, validate_entity_id, validate_marketplace_uri,
        MARKETPLACE_SCHEMA_VERSION, MAX_SAFE_INTEGER,
    },
    traits::{HasIdPath, Validatable},
    APP_PATH, PUBLIC_PATH,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[cfg(target_arch = "wasm32")]
use crate::traits::Json;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(feature = "openapi")]
use utoipa::ToSchema;

const COLLECTION_RECORD_TYPE: &str = "collection";
const MIN_NAME_LENGTH: usize = 1;
const MAX_NAME_LENGTH: usize = 80;
const MAX_DESCRIPTION_LENGTH: usize = 1_000;
const MIN_SLUG_LENGTH: usize = 1;
const MAX_SLUG_LENGTH: usize = 80;
const MIN_RULE_TAGS: usize = 1;
const MAX_RULE_TAG_LENGTH: usize = 40;

/// Maximum explicit listings in one collection (`listingIds`).
pub const MAX_COLLECTION_LISTINGS: usize = 200;
/// Maximum tags in a tag-ruled collection (`rule.tags`).
pub const MAX_COLLECTION_RULE_TAGS: usize = 10;

/// How a collection's membership is resolved. Closed-world on `kind` and its
/// members so readers fail closed on unrecognized dynamic collection rules.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PubkyMarketCollectionRule {
    /// Manual curation using the collection's explicit `listingIds`.
    ListingIds {},
    /// Dynamic membership matching seller listings carrying any of `tags`.
    #[serde(rename_all = "camelCase")]
    Tags { tags: Vec<String> },
}

#[cfg(feature = "openapi")]
impl utoipa::PartialSchema for PubkyMarketCollectionRule {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        use utoipa::openapi::schema::{
            AdditionalProperties, ArrayBuilder, ObjectBuilder, OneOfBuilder, SchemaType, Type,
        };
        let listing_ids_variant = ObjectBuilder::new()
            .property(
                "kind",
                ObjectBuilder::new()
                    .schema_type(SchemaType::Type(Type::String))
                    .enum_values(Some(["listing_ids"])),
            )
            .required("kind")
            .additional_properties(Some(AdditionalProperties::FreeForm(false)));
        let tags_variant = ObjectBuilder::new()
            .property(
                "kind",
                ObjectBuilder::new()
                    .schema_type(SchemaType::Type(Type::String))
                    .enum_values(Some(["tags"])),
            )
            .property(
                "tags",
                ArrayBuilder::new()
                    .items(ObjectBuilder::new().schema_type(SchemaType::Type(Type::String)))
                    .min_items(Some(MIN_RULE_TAGS))
                    .max_items(Some(MAX_COLLECTION_RULE_TAGS)),
            )
            .required("kind")
            .required("tags")
            .additional_properties(Some(AdditionalProperties::FreeForm(false)));
        OneOfBuilder::new()
            .item(listing_ids_variant)
            .item(tags_variant)
            .into()
    }
}

#[cfg(feature = "openapi")]
impl ToSchema for PubkyMarketCollectionRule {}

impl PubkyMarketCollectionRule {
    fn sanitize(self) -> Self {
        match self {
            Self::ListingIds {} => Self::ListingIds {},
            Self::Tags { tags } => Self::Tags {
                tags: tags.into_iter().map(|tag| tag.trim().to_string()).collect(),
            },
        }
    }

    fn validate(&self) -> Result<(), String> {
        match self {
            Self::ListingIds {} => Ok(()),
            Self::Tags { tags } => {
                if !(MIN_RULE_TAGS..=MAX_COLLECTION_RULE_TAGS).contains(&tags.len()) {
                    return Err(format!(
                        "Validation Error: collection rule tags must contain {MIN_RULE_TAGS}-{MAX_COLLECTION_RULE_TAGS} entries"
                    ));
                }
                for tag in tags {
                    let length = tag.chars().count();
                    if !(1..=MAX_RULE_TAG_LENGTH).contains(&length) {
                        return Err(format!(
                            "Validation Error: collection rule tags must be 1-{MAX_RULE_TAG_LENGTH} characters"
                        ));
                    }
                }
                ensure_unique(tags.iter().map(String::as_str), "collection rule tags")
            }
        }
    }
}

/// Represents a merchant-curated collection of listings on the seller's homeserver.
///
/// URI: `/pub/pubky.app/marketplace/v1/collections/:collection_id.json`
///
/// Extends the first-class `collection` record (`FG9 = a`) with optional
/// open-world fields `slug`, `sortOrder`, and `rule` (`listing_ids` vs `tags`).
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "openapi", derive(ToSchema))]
pub struct PubkyMarketCollection {
    /// Marketplace contract version, always `1`.
    pub schema_version: i64,
    /// Record discriminator, always `"collection"`.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(skip))]
    pub record_type: String,
    /// z-base-32 pubky of the seller.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(skip))]
    pub owner_pubky: String,
    /// Monotonically increasing record revision, starting at 1.
    pub revision: i64,
    /// ISO-8601 creation datetime with offset.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(skip))]
    pub created_at: String,
    /// ISO-8601 last-update datetime with offset. Must not precede `created_at`.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(skip))]
    pub updated_at: String,
    /// Must match the entity id in the record's path (without `.json`).
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(skip))]
    pub collection_id: String,
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(skip))]
    pub name: String,
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(skip))]
    pub description: String,
    /// Up to 200 unique listing entity ids belonging to the seller.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(skip))]
    pub listing_ids: Vec<String>,
    /// Optional Pubky marketplace v1 cover media URI.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(skip))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover_media_url: Option<String>,
    /// Optional lowercase kebab-case URL slug (`1-80` chars, `[a-z0-9]+(-[a-z0-9]+)*`).
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(skip))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    /// Optional non-negative safe integer controlling storefront display order.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(skip))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort_order: Option<i64>,
    /// Optional membership rule (`listing_ids` vs `tags`). Absent implies `listing_ids`.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(skip))]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<PubkyMarketCollectionRule>,
}

impl PubkyMarketCollection {
    /// Creates a new `PubkyMarketCollection` instance and sanitizes it.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        owner_pubky: String,
        revision: i64,
        created_at: String,
        updated_at: String,
        collection_id: String,
        name: String,
        description: String,
        listing_ids: Vec<String>,
        cover_media_url: Option<String>,
    ) -> Self {
        Self {
            schema_version: MARKETPLACE_SCHEMA_VERSION,
            record_type: COLLECTION_RECORD_TYPE.to_string(),
            owner_pubky,
            revision,
            created_at,
            updated_at,
            collection_id,
            name,
            description,
            listing_ids,
            cover_media_url,
            slug: None,
            sort_order: None,
            rule: None,
        }
        .sanitize()
    }

    /// Sets the collection's URL slug.
    pub fn with_slug(mut self, slug: Option<String>) -> Self {
        self.slug = slug;
        self
    }

    /// Sets the collection's display sort order.
    pub fn with_sort_order(mut self, sort_order: Option<i64>) -> Self {
        self.sort_order = sort_order;
        self
    }

    /// Sets the collection's membership rule and sanitizes it.
    pub fn with_rule(mut self, rule: Option<PubkyMarketCollectionRule>) -> Self {
        self.rule = rule.map(PubkyMarketCollectionRule::sanitize);
        self
    }
}

#[cfg(target_arch = "wasm32")]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl PubkyMarketCollection {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = fromJson))]
    pub fn from_json(js_value: &JsValue) -> Result<Self, String> {
        Self::import_json(js_value)
    }

    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(js_name = toJson))]
    pub fn to_json(&self) -> Result<JsValue, String> {
        self.export_json()
    }

    /// Getter for `collection_id`.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn collection_id(&self) -> String {
        self.collection_id.clone()
    }

    /// Getter for `name`.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn name(&self) -> String {
        self.name.clone()
    }

    /// Getter for `owner_pubky`.
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn owner_pubky(&self) -> String {
        self.owner_pubky.clone()
    }
}

#[cfg(target_arch = "wasm32")]
impl Json for PubkyMarketCollection {}

impl HasIdPath for PubkyMarketCollection {
    const PATH_SEGMENT: &'static str = "marketplace/v1/collections/";

    fn create_path(id: &str) -> String {
        if id.is_empty() {
            [PUBLIC_PATH, APP_PATH, Self::PATH_SEGMENT].concat()
        } else {
            [PUBLIC_PATH, APP_PATH, Self::PATH_SEGMENT, id, ".json"].concat()
        }
    }
}

fn validate_slug(value: &str) -> Result<(), String> {
    let length = value.chars().count();
    if !(MIN_SLUG_LENGTH..=MAX_SLUG_LENGTH).contains(&length) {
        return Err(format!(
            "Validation Error: collection slug must be {MIN_SLUG_LENGTH}-{MAX_SLUG_LENGTH} characters"
        ));
    }
    let all_parts_valid = value.split('-').all(|part| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    });
    if !all_parts_valid {
        return Err("Validation Error: collection slug must be a kebab-case identifier".into());
    }
    Ok(())
}

fn ensure_unique<'a, I: IntoIterator<Item = &'a str>>(values: I, what: &str) -> Result<(), String> {
    let mut seen = HashSet::new();
    for value in values {
        if !seen.insert(value) {
            return Err(format!("Validation Error: {what} must be unique"));
        }
    }
    Ok(())
}

impl Validatable for PubkyMarketCollection {
    fn sanitize(self) -> Self {
        Self {
            name: self.name.trim().to_string(),
            description: self.description.trim().to_string(),
            rule: self.rule.map(PubkyMarketCollectionRule::sanitize),
            ..self
        }
    }

    fn validate(&self, id: Option<&str>) -> Result<(), String> {
        if let Some(id) = id {
            validate_entity_id(id, "collection path id")?;
            if self.collection_id != id {
                return Err(
                    "Validation Error: collectionId does not match the collection path ID".into(),
                );
            }
        }

        validate_base_record(
            self.schema_version,
            &self.record_type,
            COLLECTION_RECORD_TYPE,
            &self.owner_pubky,
            self.revision,
            &self.created_at,
            &self.updated_at,
        )?;
        validate_entity_id(&self.collection_id, "collectionId")?;

        let name_length = self.name.chars().count();
        if !(MIN_NAME_LENGTH..=MAX_NAME_LENGTH).contains(&name_length) {
            return Err(format!(
                "Validation Error: collection name must be {MIN_NAME_LENGTH}-{MAX_NAME_LENGTH} characters"
            ));
        }
        if self.description.chars().count() > MAX_DESCRIPTION_LENGTH {
            return Err(format!(
                "Validation Error: collection description exceeds maximum length of {MAX_DESCRIPTION_LENGTH}"
            ));
        }

        if self.listing_ids.len() > MAX_COLLECTION_LISTINGS {
            return Err(format!(
                "Validation Error: collection supports at most {MAX_COLLECTION_LISTINGS} listingIds"
            ));
        }
        for listing_id in &self.listing_ids {
            validate_entity_id(listing_id, "listingIds entry")?;
        }
        ensure_unique(self.listing_ids.iter().map(String::as_str), "listingIds")?;

        if let Some(cover_media_url) = &self.cover_media_url {
            validate_marketplace_uri(cover_media_url, "coverMediaUrl")?;
        }
        if let Some(slug) = &self.slug {
            validate_slug(slug)?;
        }
        if let Some(sort_order) = self.sort_order {
            if !(0..=MAX_SAFE_INTEGER).contains(&sort_order) {
                return Err(
                    "Validation Error: collection sortOrder must be a non-negative safe integer"
                        .into(),
                );
            }
        }
        if let Some(rule) = &self.rule {
            rule.validate()?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::traits::Validatable;

    const OWNER: &str = "operrr8wsbpr3ue9d4qj41ge1kcc6r7fdiy6o3ugjrrhi4y77rdo";
    const COLLECTION_ID: &str = "summer";

    fn valid_collection() -> PubkyMarketCollection {
        PubkyMarketCollection::new(
            OWNER.to_string(),
            1,
            "2026-01-01T00:00:00Z".to_string(),
            "2026-01-02T00:00:00Z".to_string(),
            COLLECTION_ID.to_string(),
            "Summer Vault".to_string(),
            "Warm weather favorites.".to_string(),
            vec!["boots_01".to_string(), "jacket_02".to_string()],
            Some(format!(
                "pubky://{OWNER}/pub/pubky.app/marketplace/v1/media/cover_01"
            )),
        )
    }

    fn roundtrip(c: &PubkyMarketCollection) -> PubkyMarketCollection {
        let json = serde_json::to_vec(c).unwrap();
        <PubkyMarketCollection as Validatable>::try_from(&json, COLLECTION_ID).unwrap()
    }

    #[test]
    fn test_create_path_and_legacy_roundtrip() {
        assert_eq!(
            PubkyMarketCollection::create_path(COLLECTION_ID),
            "/pub/pubky.app/marketplace/v1/collections/summer.json"
        );
        assert_eq!(
            PubkyMarketCollection::create_path(""),
            "/pub/pubky.app/marketplace/v1/collections/"
        );
        let c = valid_collection();
        let val = serde_json::to_value(&c).unwrap();
        for key in ["slug", "sortOrder", "rule"] {
            assert!(val.get(key).is_none());
        }
        assert_eq!(roundtrip(&c), c);
    }

    #[test]
    fn test_extended_collection_rules_roundtrip_and_unknown_rule_fails_closed() {
        let manual = valid_collection()
            .with_slug(Some("summer-vault".into()))
            .with_sort_order(Some(0))
            .with_rule(Some(PubkyMarketCollectionRule::ListingIds {}));
        let manual_val = serde_json::to_value(&manual).unwrap();
        assert_eq!(manual_val["slug"], "summer-vault");
        assert_eq!(manual_val["sortOrder"], 0);
        assert_eq!(
            manual_val["rule"],
            serde_json::json!({"kind": "listing_ids"})
        );
        assert_eq!(roundtrip(&manual), manual);

        let mut tagged = valid_collection()
            .with_slug(Some("90s-outerwear".into()))
            .with_sort_order(Some(10))
            .with_rule(Some(PubkyMarketCollectionRule::Tags {
                tags: vec!["  vintage  ".into(), "outerwear".into()],
            }));
        tagged.listing_ids.clear();
        assert_eq!(
            serde_json::to_value(&tagged).unwrap()["rule"],
            serde_json::json!({"kind": "tags", "tags": ["vintage", "outerwear"]})
        );
        assert_eq!(roundtrip(&tagged), tagged);

        for bad_rule in [
            serde_json::json!({"kind": "price_under", "maxMinor": 5000}),
            serde_json::json!({"kind": "listing_ids", "tags": ["vintage"]}),
            serde_json::json!({"kind": "tags", "tags": ["vintage"], "extra": true}),
        ] {
            let mut val = serde_json::to_value(valid_collection()).unwrap();
            val["rule"] = bad_rule;
            let bytes = serde_json::to_vec(&val).unwrap();
            assert!(
                <PubkyMarketCollection as Validatable>::try_from(&bytes, COLLECTION_ID).is_err()
            );
        }

        let mut open = serde_json::to_value(valid_collection()).unwrap();
        open["futureField"] = serde_json::json!(true);
        let bytes = serde_json::to_vec(&open).unwrap();
        assert!(<PubkyMarketCollection as Validatable>::try_from(&bytes, COLLECTION_ID).is_ok());
    }

    #[test]
    fn test_validation_rejects_malformed_fields() {
        assert!(valid_collection().validate(Some("other")).is_err());
        let mut dup = valid_collection();
        dup.listing_ids = vec!["boots_01".into(), "boots_01".into()];
        assert!(dup.validate(Some(COLLECTION_ID)).is_err());

        let mut too_many = valid_collection();
        too_many.listing_ids = (0..=MAX_COLLECTION_LISTINGS)
            .map(|i| format!("l_{i}"))
            .collect();
        assert!(too_many.validate(Some(COLLECTION_ID)).is_err());

        for bad_slug in [
            "",
            "Summer",
            "summer_vault",
            "-summer",
            "summer-",
            "summer--vault",
            "summer vault",
            "a/b",
            &"a".repeat(MAX_SLUG_LENGTH + 1),
        ] {
            assert!(
                valid_collection()
                    .with_slug(Some(bad_slug.into()))
                    .validate(Some(COLLECTION_ID))
                    .is_err(),
                "slug {bad_slug:?}"
            );
        }
        for bad_order in [-1, MAX_SAFE_INTEGER + 1] {
            assert!(valid_collection()
                .with_sort_order(Some(bad_order))
                .validate(Some(COLLECTION_ID))
                .is_err());
        }
        let bad_tag_sets: Vec<Vec<String>> = vec![
            vec![],
            vec!["   ".into()],
            vec!["vintage".into(), "vintage".into()],
            vec!["x".repeat(MAX_RULE_TAG_LENGTH + 1)],
            (0..=MAX_COLLECTION_RULE_TAGS)
                .map(|i| format!("tag{i}"))
                .collect(),
        ];
        for tags in bad_tag_sets {
            assert!(valid_collection()
                .with_rule(Some(PubkyMarketCollectionRule::Tags { tags }))
                .validate(Some(COLLECTION_ID))
                .is_err());
        }
        for bad_cover_url in [
            "https://example.com/cover.png".to_string(),
            format!("pubky://{OWNER}/pub/pubky.app/marketplace/v1/../../files/item"),
            format!("pubky://{OWNER}/pub/pubky.app/marketplace/v1/media/../../../files/item"),
            format!("pubky://{OWNER}/pub/pubky.app/marketplace/v1/./media/cover_01"),
            format!("pubky://{OWNER}/pub/pubky.app/marketplace/v1/media/../cover_01"),
            format!("pubky://{OWNER}/pub/pubky.app/marketplace/v1/media//cover_01"),
            format!("pubky://{OWNER}/pub/pubky.app/marketplace/v1/media/"),
        ] {
            let mut bad_cover = valid_collection();
            bad_cover.cover_media_url = Some(bad_cover_url.clone());
            assert!(
                bad_cover.validate(Some(COLLECTION_ID)).is_err(),
                "coverMediaUrl {bad_cover_url} must be rejected"
            );
        }

        let mut bad_timestamps = valid_collection();
        bad_timestamps.created_at = "2026-01-01T00:00:00.0009Z".into();
        bad_timestamps.updated_at = "2026-01-01T00:00:00.0001Z".into();
        assert!(bad_timestamps.validate(Some(COLLECTION_ID)).is_err());

        let mut ok_timestamps = valid_collection();
        ok_timestamps.created_at = "2026-01-01T00:00:00.0001Z".into();
        ok_timestamps.updated_at = "2026-01-01T00:00:00.0009Z".into();
        assert!(ok_timestamps.validate(Some(COLLECTION_ID)).is_ok());
    }
}
