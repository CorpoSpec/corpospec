//! Creator-pillar entity types — the home for businesses whose primary
//! product is the creator's audience: their channels, audience
//! aggregates, content series, individual videos, sponsorship deals,
//! typed revenue streams, and digital products.
//!
//! Platform-agnostic by construction. The seven entity types
//! (`Channel`, `AudienceSnapshot`, `ContentSeries`, `Video`,
//! `Sponsorship`, `RevenueStream`, `DigitalProduct`) carry a
//! `CreatorPlatform` discriminator where applicable, and platform-side
//! identifiers are exposed through neutrally-named fields
//! (`platform_channel_id`, `platform_video_id`, `platform_uploads_id`).
//! Connectors for new platforms (Twitch, TikTok, Substack, Patreon, …)
//! extend the `CreatorPlatform` enum and reuse the existing entity
//! shape — no field renames required.
//!
//! The pillar activates only when an `Entity` declares
//! `business_type: creator_business`; tenants whose business types do
//! not include creator-business never instantiate these types.

pub mod audience_snapshot;
pub mod channel;
pub mod common;
pub mod content_series;
pub mod digital_product;
pub mod revenue_stream;
pub mod sponsorship;
pub mod video;

pub use audience_snapshot::*;
pub use channel::*;
pub use common::*;
pub use content_series::*;
pub use digital_product::*;
pub use revenue_stream::*;
pub use sponsorship::*;
pub use video::*;
