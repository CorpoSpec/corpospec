use serde::{Deserialize, Serialize};

use crate::common::*;

// ========== Brand Foundation ==========

/// Brand archetype based on Jungian archetypes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum BrandArchetypeEnum {
    Creator,
    Ruler,
    Sage,
    Explorer,
    Hero,
    Outlaw,
    Magician,
    Everyman,
    Lover,
    Caregiver,
    Jester,
    Innocent,
}

/// A named personality trait with intensity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PersonalityTrait {
    pub name: String,
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 5)))]
    pub intensity: i64,
}

/// Spectrum axis for brand personality positioning.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SpectrumAxis {
    pub name: String,
    pub left_pole: String,
    pub right_pole: String,
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 10)))]
    pub position: i64,
}

/// Brand personality definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandPersonality {
    pub archetype: BrandArchetypeEnum,
    pub traits: Vec<PersonalityTrait>,
    #[serde(default)]
    pub spectrum_axes: Vec<SpectrumAxis>,
}

/// Brand positioning statement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandPositioning {
    pub frame_of_reference: String,
    pub point_of_difference: String,
    pub reason_to_believe: String,
    pub target_audience: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub institutional_framing: Option<String>,
}

/// Brand narrative structure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandNarrative {
    pub origin: String,
    pub conflict: String,
    pub solution: String,
    pub hero: String,
    pub villain: String,
    /// Optional metaphor or comparison that clarifies the brand narrative
    /// (e.g. "Stripe for accountants"). Not every brand has or needs an analogy;
    /// omit if none applies rather than forcing an awkward fit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analogy: Option<String>,
}

/// Core brand value with behavioral definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandValue {
    pub name: String,
    pub description: String,
    pub behavioral_definition: String,
    pub anti_pattern: String,
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub priority_rank: i64,
}

/// Brand foundation: purpose, values, personality, positioning.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandFoundation {
    /// Palette selected for this brand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-colors"])))]
    pub colors_ref: Option<PathRef>,
    /// Type system selected for this brand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-typography"])))]
    pub typography_ref: Option<PathRef>,
    /// Logo rules selected for this brand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-logo"])))]
    pub logo_ref: Option<PathRef>,
    /// Icon set selected for this brand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-iconography"])))]
    pub iconography_ref: Option<PathRef>,
    /// Default writing guidance for this brand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-voice"])))]
    pub voice_ref: Option<PathRef>,
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub name: String,
    pub purpose: String,
    pub values: Vec<BrandValue>,
    pub personality: BrandPersonality,
    pub positioning: BrandPositioning,
    pub promise: String,
    /// Additional brand taglines used in campaigns, launches, or context-specific
    /// surfaces (e.g. `["Company as Code.", "AI runs operations. You run the business."]`).
    /// The primary tagline belongs on the brand logo record; this array holds
    /// the secondary set that markets alongside it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secondary_taglines: Vec<String>,
    /// Optional founding story and narrative arc (origin, conflict, solution,
    /// hero, villain). Useful for long-form content, pitch decks, and
    /// onboarding material; not required for brands that communicate purely
    /// through product and positioning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrative: Option<BrandNarrative>,
    #[serde(default)]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["bdr"])))]
    pub related_decisions: Vec<PathRef>,
}

// ========== Brand Colors ==========

/// A named brand color. Hex is the single source of truth.
/// RGB/HSL/CMYK are derivable and excluded (D2).
/// Pantone is kept because it is a physical standard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandColor {
    pub name: String,
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^#[0-9A-Fa-f]{3,8}$")))]
    pub hex: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pantone: Option<String>,
}

/// Semantic color token with light/dark variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SemanticColor {
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^#[0-9A-Fa-f]{3,8}$")))]
    pub default_hex: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^#[0-9A-Fa-f]{3,8}$")))]
    pub light_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^#[0-9A-Fa-f]{3,8}$")))]
    pub dark_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^#[0-9A-Fa-f]{3,8}$")))]
    pub on_color_hex: Option<String>,
}

/// Semantic color tokens for status indicators.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SemanticColorTokens {
    pub success: SemanticColor,
    pub warning: SemanticColor,
    pub error: SemanticColor,
    pub info: SemanticColor,
}

/// Color mode type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ColorMode {
    Light,
    Dark,
    HighContrast,
}

/// UI color tokens for a specific mode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct UiColorTokens {
    pub mode: ColorMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_primary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_secondary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_elevated: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_primary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_secondary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_disabled: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_default: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_focused: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interactive_default: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interactive_hover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interactive_pressed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interactive_disabled: Option<String>,
}

/// Image treatment in dark mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ImageTreatment {
    None,
    LuminosityAdjusted,
    DimOverlay,
}

/// Dark mode configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DarkModeConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_follow_os: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_override: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_treatment: Option<ImageTreatment>,
}

/// WCAG accessibility standard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum WcagStandard {
    Wcag21Aa,
    Wcag21Aaa,
    Wcag30,
}

/// Minimum contrast ratio for WCAG 2.1 Level AA normal text (1.4.3).
pub const WCAG_AA_MIN_RATIO: f64 = 4.5;
/// Minimum contrast ratio for WCAG 2.1 Level AAA normal text (1.4.6). WCAG 3.0
/// (APCA) uses a different model, but until that model lands the 7.0 threshold
/// is the conservative enhanced-contrast floor.
pub const WCAG_AAA_MIN_RATIO: f64 = 7.0;

/// Color contrast pair.
///
/// Only the measured `contrast_ratio` is stored. Whether the pair clears WCAG
/// AA / AAA is derived from the ratio against the published thresholds
/// ([`ContrastPair::passes_aa`] / [`ContrastPair::passes_aaa`]) — storing the
/// booleans would duplicate a derivable fact (CorpoSpec DRY principle, F056).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ContrastPair {
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^#[0-9A-Fa-f]{3,8}$")))]
    pub foreground: String,
    #[cfg_attr(feature = "schema", schemars(extend("pattern" = "^#[0-9A-Fa-f]{3,8}$")))]
    pub background: String,
    pub contrast_ratio: f64,
    /// Short explanation of why a failing WCAG pair is intentionally retained
    /// in the palette (e.g. "brand-orange on white fails — documented; never
    /// use for text"). When set, Layer 4 WCAG enforcement treats the pair as
    /// an acknowledged exception rather than a validation failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub documented_exception: Option<String>,
}

impl ContrastPair {
    /// Whether this pair clears the WCAG 2.1 AA normal-text threshold.
    /// Derived from `contrast_ratio` — never stored (F056, DRY).
    pub fn passes_aa(&self) -> bool {
        self.contrast_ratio >= WCAG_AA_MIN_RATIO
    }

    /// Whether this pair clears the WCAG 2.1 AAA normal-text threshold.
    /// Derived from `contrast_ratio` — never stored (F056, DRY).
    pub fn passes_aaa(&self) -> bool {
        self.contrast_ratio >= WCAG_AAA_MIN_RATIO
    }
}

/// Color accessibility configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ColorAccessibility {
    pub standard: WcagStandard,
    pub pairs: Vec<ContrastPair>,
}

/// Data visualization palette type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum DataVizType {
    Categorical,
    Sequential,
    Diverging,
}

/// Data visualization color palette.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct DataVizPalette {
    pub palette_type: DataVizType,
    pub colors: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colorblind_safe: Option<bool>,
}

/// Brand color system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandColors {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub primary_palette: Vec<BrandColor>,
    #[serde(default)]
    pub secondary_palette: Vec<BrandColor>,
    #[serde(default)]
    pub neutral_palette: Vec<BrandColor>,
    #[serde(default)]
    pub semantic_palette: Vec<BrandColor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic_tokens: Option<SemanticColorTokens>,
    #[serde(default)]
    pub ui_tokens: Vec<UiColorTokens>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark_mode: Option<DarkModeConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessibility: Option<ColorAccessibility>,
    #[serde(default)]
    pub data_visualization: Vec<DataVizPalette>,
}

// ========== Brand Typography ==========

/// Font source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum FontSource {
    GoogleFonts,
    AdobeFonts,
    Custom,
    System,
    SelfHosted,
}

/// Font license type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum FontLicense {
    Ofl,
    Apache2,
    Commercial,
    Proprietary,
}

/// Typeface role.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum TypeRole {
    Display,
    Body,
    Ui,
    Mono,
    Hand,
}

/// Type family definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TypeFamily {
    pub name: String,
    pub source: FontSource,
    pub license: FontLicense,
    pub roles: Vec<TypeRole>,
    #[serde(default)]
    pub fallback_stack: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variable_font: Option<bool>,
    #[serde(default)]
    pub file_refs: Vec<String>,
}

/// Script coverage entry for internationalization.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ScriptCoverage {
    pub script: String,
    pub typeface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rtl: Option<bool>,
}

/// Text transform type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum TextTransform {
    None,
    Uppercase,
    Lowercase,
    Capitalize,
}

/// Type scale token. Includes size_rem as Option<f64> (D2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TypeScaleToken {
    pub name: String,
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub size_px: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_rem: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 2.5)))]
    pub line_height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter_spacing_em: Option<f64>,
    /// Optional per-token font weight override. Many tokens inherit the family
    /// default weight; only set this when a specific scale step (e.g. `display`
    /// at 700) needs to deviate. Must be one of the nine standard CSS weights:
    /// 100, 200, 300, 400, 500, 600, 700, 800, 900.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(
        feature = "schema",
        schemars(extend("enum" = [100, 200, 300, 400, 500, 600, 700, 800, 900]))
    )]
    pub weight: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<TextTransform>,
}

/// Weight rule for approved usage contexts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct WeightRule {
    /// Numeric CSS font weight. Must be one of the nine standard values:
    /// 100 (Thin), 200 (ExtraLight), 300 (Light), 400 (Regular), 500 (Medium),
    /// 600 (SemiBold), 700 (Bold), 800 (ExtraBold), 900 (Black).
    #[cfg_attr(
        feature = "schema",
        schemars(extend("enum" = [100, 200, 300, 400, 500, 600, 700, 800, 900]))
    )]
    pub weight_value: i64,
    pub weight_name: String,
    #[serde(default)]
    pub approved_contexts: Vec<String>,
    #[serde(default)]
    pub prohibited_contexts: Vec<String>,
}

/// Text alignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum TextAlignment {
    Left,
    Center,
    Right,
    Justify,
}

/// Typographic rules and constraints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TypographicRules {
    /// Maximum measure (line length) in characters. 45-75 is the typical
    /// readable range for body text; values outside this band should be
    /// justified by context (e.g. code blocks, tabular content).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub max_line_length_ch: Option<i64>,
    /// Default text alignment for long-form content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment: Option<TextAlignment>,
    /// Whether automatic hyphenation is permitted. Typically disabled for
    /// display type and brand headlines; acceptable for justified body copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hyphenation: Option<bool>,
    /// Free-form capitalization rules (e.g. "Headlines use Title Case",
    /// "Button labels use Sentence case"). Each entry is one enforceable rule.
    #[serde(default)]
    pub capitalization_rules: Vec<String>,
}

/// Figure style.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum FigureStyle {
    Lining,
    Oldstyle,
}

/// Figure alignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum FigureAlignment {
    Proportional,
    Tabular,
}

/// Numeric typography settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct NumericTypography {
    /// Figure style for numerals. `lining` aligns all digits to the cap height
    /// (prefer in UI, tables, dashboards); `oldstyle` mixes ascenders and
    /// descenders for a softer, more editorial feel in running text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figure_style: Option<FigureStyle>,
    /// Figure alignment. `tabular` gives every digit the same advance width
    /// (required for columns of numbers); `proportional` lets each digit take
    /// its natural width (preferred for prose).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub figure_alignment: Option<FigureAlignment>,
}

/// Brand typography system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandTypography {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub families: Vec<TypeFamily>,
    #[serde(default)]
    pub script_coverage: Vec<ScriptCoverage>,
    #[serde(default)]
    pub type_scale: Vec<TypeScaleToken>,
    #[serde(default)]
    pub weight_rules: Vec<WeightRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typographic_rules: Option<TypographicRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numeric_typography: Option<NumericTypography>,
}

// ========== Brand Logo ==========

/// Logo composition type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum LogoComposition {
    Horizontal,
    Stacked,
    SymbolOnly,
    WordmarkOnly,
    Full,
}

/// Primary or variant logo mark.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LogoMark {
    pub composition: LogoComposition,
    #[serde(default)]
    pub file_refs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_size_px: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_size_mm: Option<f64>,
}

/// Logo variant for specific use cases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LogoVariant {
    pub id: String,
    pub name: String,
    pub composition: LogoComposition,
    pub use_case: String,
    #[serde(default)]
    pub file_refs: Vec<String>,
    #[serde(default)]
    pub contexts_approved: Vec<String>,
    #[serde(default)]
    pub contexts_prohibited: Vec<String>,
}

/// Background type for logo color expressions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum BackgroundType {
    White,
    Black,
    BrandColor,
    Dark,
    Transparent,
}

/// Logo color expression for a given background.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LogoColorExpression {
    pub id: String,
    pub background_type: BackgroundType,
    pub foreground_colors: Vec<String>,
}

/// Clear space requirements around the logo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ClearSpace {
    pub formula: String,
    pub reference_element: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_px: Option<i64>,
    /// Optional absolute fallback in millimetres for print contexts. Normally
    /// derived from `formula` applied to the reproduction size; specify it
    /// only when a hard floor is mandated independent of the formula (e.g.
    /// regulatory packaging, co-branded templates).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_mm: Option<f64>,
}

/// Logo usage rules and prohibitions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LogoUsageRules {
    pub prohibited: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved_background_contrast_minimum: Option<f64>,
}

/// Logo sizing tier with variant requirements.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LogoSizingTier {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_px: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_px: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_variant: Option<String>,
}

/// Favicon size specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FaviconSize {
    /// Square edge length in pixels. Standard values are 16, 32, 48, 180
    /// (Apple touch icon), 192, 512 (Android/PWA manifest).
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub px: i64,
    /// Optional repo-relative path to the rendered asset. May be absent when
    /// the size is declared as a specification target and the asset is
    /// generated at build time from a source SVG.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_ref: Option<String>,
    /// Optional platform hint (e.g. `ios`, `android`, `windows-tile`). Omit
    /// for generic browser favicons that are not platform-specific.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
}

/// Favicon specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct FaviconSpec {
    pub sizes: Vec<FaviconSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
}

/// Logo animation specification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LogoAnimation {
    /// Duration in milliseconds of the entry/intro phase (e.g. fade-in,
    /// draw-on, scale-up). Must be non-negative; 0 disables the entry phase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub entry_duration_ms: Option<i64>,
    /// Duration in milliseconds the logo is held at rest between entry and
    /// exit phases. Use 0 for instantaneous transitions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub hold_duration_ms: Option<i64>,
    /// Duration in milliseconds of the exit/outro phase (e.g. fade-out,
    /// collapse). Must be non-negative; 0 disables the exit phase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub exit_duration_ms: Option<i64>,
    /// Repo-relative paths to animation source files (Lottie JSON, MP4, WebM,
    /// animated SVG, After Effects project). Multiple entries allow providing
    /// the same animation in several formats for different consumers.
    #[serde(default)]
    pub file_refs: Vec<String>,
    /// Whether the animation loops indefinitely after the exit phase. Typical
    /// splash screens set this to `false`; ambient brand moments set `true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_animation: Option<bool>,
}

/// Brand logo definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandLogo {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub primary: LogoMark,
    #[serde(default)]
    pub variants: Vec<LogoVariant>,
    #[serde(default)]
    pub color_expressions: Vec<LogoColorExpression>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear_space: Option<ClearSpace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_rules: Option<LogoUsageRules>,
    #[serde(default)]
    pub sizing_tiers: Vec<LogoSizingTier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favicon: Option<FaviconSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<LogoAnimation>,
}

// ========== Brand Voice ==========

/// Voice dimension defining how the brand communicates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct VoiceDimension {
    pub name: String,
    pub definition: String,
    pub sounds_like: Vec<String>,
    pub does_not_sound_like: Vec<String>,
}

/// Tone adjustment for a specific context.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct ToneContext {
    pub situation: String,
    pub tone_adjustments: Vec<String>,
    #[serde(default)]
    pub examples: Vec<String>,
}

/// Humor level.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum HumorLevel {
    None,
    Subtle,
    Overt,
}

/// Writing principles and constraints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct WritingPrinciples {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_voice_required: Option<bool>,
    /// Optional upper bound on words per sentence. Typical values are 15-25
    /// for UI and marketing copy. Omit when the brand does not enforce a
    /// sentence-length cap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub max_sentence_words: Option<i64>,
    /// Optional upper bound on sentences per paragraph. 3-5 is typical for
    /// readable long-form content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub max_paragraph_sentences: Option<i64>,
    /// Target audience reading level. Free-form because multiple taxonomies
    /// exist (Flesch-Kincaid grade like "grade 8", Flesch reading ease score,
    /// CEFR like "B2", or plain descriptors like "general audience").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_reading_level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contractions_allowed: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub humor_level: Option<HumorLevel>,
}

/// Terminology entry with preferred and prohibited terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct TermEntry {
    pub preferred: String,
    #[serde(default)]
    pub prohibited: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_context: Option<String>,
}

/// Style guide reference.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct StyleGuideRef {
    /// Primary external style guide the brand adheres to. Free-form string:
    /// a canonical name (e.g. "AP Stylebook", "Chicago Manual of Style"),
    /// a repo path, or a URL. Consumers that need strict URI validation
    /// should additionally apply `format: uri` locally.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_guide: Option<String>,
    /// Canonical date format for this brand, expressed as a format token
    /// string (e.g. `YYYY-MM-DD`, `MMMM D, YYYY`, `D.M.YYYY`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_format: Option<String>,
    /// Canonical number format. Specify the thousands separator, decimal
    /// mark, and grouping (e.g. `1,234.56` US, `1.234,56` DE, `1 234,56` FR).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number_format: Option<String>,
    /// Canonical currency format including symbol position and spacing
    /// (e.g. `$1,234.56`, `1.234,56 EUR`, `CHF 1'234.56`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency_format: Option<String>,
}

/// UI copy guidelines by component type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct UiCopyGuidelines {
    /// Guidance for action/button labels (e.g. "Use sentence case, start with
    /// a verb, aim for 1-3 words, avoid `Submit`/`OK`").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button_labels: Option<String>,
    /// Guidance for error messages (e.g. "State what went wrong, why, and
    /// what to do next; never blame the user; avoid stack traces").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_messages: Option<String>,
    /// Guidance for empty-state copy (e.g. "Explain what will appear, give a
    /// concrete first action, keep tone encouraging not apologetic").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empty_states: Option<String>,
    /// Guidance for tooltip copy (e.g. "Max 80 characters, sentence case, no
    /// trailing period unless multi-sentence; describe purpose not mechanics").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltips: Option<String>,
}

/// Translation strategy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum TranslationStrategy {
    Translate,
    Transcreate,
    Both,
}

/// Brand term handling in translation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum BrandTermHandling {
    Transliterate,
    Translate,
    RetainEnglish,
}

/// Localization guidelines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct LocalizationGuidelines {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strategy: Option<TranslationStrategy>,
    /// How brand-owned terms (product names, taglines, trademarks) are
    /// handled during translation. Typically required for multi-locale brands,
    /// but omitted for single-locale brands where the question is moot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brand_terms_handling: Option<BrandTermHandling>,
    #[serde(default)]
    pub markets_with_custom_tone: Vec<String>,
}

/// Brand voice and tone definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandVoice {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub dimensions: Vec<VoiceDimension>,
    #[serde(default)]
    pub tone_matrix: Vec<ToneContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub writing_principles: Option<WritingPrinciples>,
    #[serde(default)]
    pub terminology: Vec<TermEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_guide: Option<StyleGuideRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_copy_guidelines: Option<UiCopyGuidelines>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub localization: Option<LocalizationGuidelines>,
}

// ========== Brand Architecture ==========

/// Brand architecture model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum ArchitectureModel {
    /// Single brand with no sub-brands or product lines. The brand IS the
    /// product (KICKGEIST, most B2C apps). Distinct from `BrandedHouse`,
    /// which has sub-brands under a master brand.
    Monolithic,
    BrandedHouse,
    Endorsed,
    HouseOfBrands,
    Hybrid,
}

/// Sub-brand relationship type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum SubBrandRelationship {
    Primary,
    Endorsed,
    Independent,
    Feature,
}

/// Sub-brand within the architecture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct SubBrand {
    pub name: String,
    pub relationship_type: SubBrandRelationship,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Visual independence from the master brand on a 1-5 scale.
    /// 1 = identical visual system (branded house, e.g. Google Maps).
    /// 3 = shared core with distinct treatment (endorsed).
    /// 5 = fully independent visual identity (house of brands).
    /// Omit when the architecture model alone adequately describes the
    /// relationship and a numeric score would be noise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1, max = 5)))]
    pub visual_independence_level: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product", "product-feature"])))]
    pub product_ref: Option<PathRef>,
}

/// Naming convention rules. Includes examples (D2: non-derivable).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct NamingConvention {
    /// Human-readable naming pattern for sub-brands and products. May be a
    /// regex, a template like `{Master} {ProductNoun}`, or a prose rule.
    /// Consumed by reviewers and AI assistants during naming decisions.
    pub pattern: String,
    /// Concrete examples of names that satisfy `pattern`. Kept explicit
    /// because examples cannot be derived from the pattern alone (D2).
    #[serde(default)]
    pub examples: Vec<String>,
    /// Optional upper bound on full product/sub-brand name length in
    /// characters. Drives UI truncation decisions and trademark screening.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub max_characters: Option<i64>,
    /// Patterns that must NOT be used (e.g. trademarked terms, reserved
    /// prefixes, competitor names, abbreviations with negative connotations).
    #[serde(default)]
    pub prohibited_patterns: Vec<String>,
}

/// Co-branding rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct CoBrandingRules {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub separator_style: Option<String>,
    /// Maximum size ratio of the partner mark relative to this brand's mark.
    /// 1.0 = equal size (endorsement-parity). >1.0 allows the partner to be
    /// visually larger (e.g. co-sponsored event where the partner is primary).
    /// Capped at 5.0 because anything beyond that effectively hides this brand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0, max = 5.0)))]
    pub max_size_ratio: Option<f64>,
    /// Minimum clear space between the two marks in pixels. Non-negative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub min_clear_space_px: Option<i64>,
    #[serde(default)]
    pub approved_arrangements: Vec<String>,
    #[serde(default)]
    pub prohibited_contexts: Vec<String>,
}

/// Brand governance rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandGovernance {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role"])))]
    pub owner: PathRef,
    /// Change types that trigger formal review before publication. Typical
    /// entries: `logo-modifications`, `primary-palette-changes`,
    /// `naming-new-sub-brand`, `co-branding-agreements`. Keep entries
    /// imperative and specific so AI agents and humans agree on scope.
    #[serde(default)]
    pub review_required_for: Vec<String>,
    /// Prose description of how approvals flow from request to decision
    /// (who reviews, in what order, with which artefacts). Optional for
    /// gradual adoption, but strongly recommended alongside `owner`:
    /// without it, `review_required_for` has no enforceable mechanism.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_process: Option<String>,
}

/// Brand version history entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandVersionEntry {
    pub version: String,
    pub date: IsoDate,
    pub changes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    /// PathRef to the person or role who formally approved this version.
    /// Optional because early versions and solo-founder brands may lack a
    /// separate approver; populate as soon as governance exists so the audit
    /// trail is complete.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["person", "role"])))]
    pub approved_by: Option<PathRef>,
}

/// Brand architecture definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandArchitecture {
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: PathRef,
    pub model: ArchitectureModel,
    pub master_brand: String,
    #[serde(default)]
    pub sub_brands: Vec<SubBrand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub naming_convention: Option<NamingConvention>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub co_branding: Option<CoBrandingRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub governance: Option<BrandGovernance>,
    #[serde(default)]
    pub version_history: Vec<BrandVersionEntry>,
}

// ========== Asset Catalog ==========

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum AssetKind {
    Logo,
    SplashImage,
    AdaptiveIcon,
    Font,
    MarketingBackground,
    Iconography,
    Photography,
    Wordmark,
    Other { name: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct BrandAsset {
    pub slug: String,
    pub kind: AssetKind,
    pub file_ref: String,
    pub role: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["product", "brand-portfolio"])))]
    pub used_in: Vec<crate::common::PathRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Inventory of brand assets — logos, fonts, illustration sets, sound marks,
/// motion files — addressable by PathRef. Each entry pairs a file reference
/// with a role (`logo-primary`, `font-display`, `motion-loader`) and the
/// surfaces it ships on. The catalog is the single source of truth that other
/// brand records (logo, typography, iconography, photography) point into; it
/// MUST stay in sync with what the repository actually contains.
///
/// Scope: one per company. Lives at `brand/asset-catalog.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Brand Asset Catalog"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct AssetCatalog {
    /// PathRef of this record (conventionally `brand/asset-catalog`). Optional
    /// for back-compat with catalogs embedded inside other brand records;
    /// required when stored as a standalone pillar file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: Option<crate::common::PathRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assets: Vec<BrandAsset>,
}

// ========== Iconography ==========

/// Icon weight (stroke thickness family).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum IconWeight {
    Thin,
    Regular,
    Bold,
    Filled,
    Duotone,
}

/// Icon style (visual treatment family).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum IconStyle {
    Outlined,
    Filled,
    Rounded,
    Sharp,
    TwoTone,
}

/// A single icon variant in the system (e.g. "regular-outlined-24px").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IconVariant {
    /// Short slug identifying the variant (e.g. `regular-outlined-24`).
    pub slug: String,
    /// Display name of the variant.
    pub name: String,
    pub weight: IconWeight,
    pub style: IconStyle,
    /// Stroke width in pixels at the base grid size (optional — filled variants
    /// may omit).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub stroke_width_px: Option<f64>,
    /// Corner radius in pixels (applies to rounded / sharp distinctions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0.0)))]
    pub corner_radius_px: Option<f64>,
    /// Surfaces where this variant is used (navigation, list rows, empty
    /// states, etc.).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub use_cases: Vec<String>,
}

/// Keyline grid used to align icon shapes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IconGrid {
    /// Base grid size in pixels (e.g. 24 for a 24×24 canvas).
    #[cfg_attr(feature = "schema", schemars(range(min = 1)))]
    pub base_size_px: i64,
    /// Padding (safe area) from the edge of the canvas, in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "schema", schemars(range(min = 0)))]
    pub padding_px: Option<i64>,
    /// Canonical keyline shapes (e.g. `["circle-18", "square-16", "rect-20x16"]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keyline_shapes: Vec<String>,
}

/// Brand iconography system. Captures the systematic rules behind every icon
/// the brand ships — weights, styles, grids, and production sources —
/// independent of the individual assets enumerated in `AssetCatalog`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Brand Iconography"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct IconographySystem {
    /// PathRef of this record (conventionally `brand/iconography`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: crate::common::PathRef,
    /// Display name of the icon system (e.g. `"Unstarter Duotone"`,
    /// `"KICKGEIST Sport"`).
    pub name: String,
    /// The grid that icon shapes align to.
    pub grid: IconGrid,
    /// Variants (weights × styles × sizes) shipped by this system.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<IconVariant>,
    /// PathRefs to production source files (SVG sets, Figma components,
    /// font-icon glyph maps).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["artefact"])))]
    pub source_files: Vec<crate::common::PathRef>,
    /// Conventions for applying colour to icons (fill rules, duotone pairs,
    /// semantic-colour binding).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_usage: Option<String>,
    /// Anti-patterns — how icons must NOT be used (e.g. "never rotate",
    /// "never apply drop shadows").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub anti_patterns: Vec<String>,
}

// ========== Photography ==========

/// Photography style archetype. Captures the visual register a brand shoots in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub enum PhotographyStyle {
    /// Staged studio photography.
    Editorial,
    /// On-location, real-world.
    Documentary,
    /// Product-only, no people.
    Product,
    /// Abstract, conceptual imagery.
    Conceptual,
    /// Cinematic film-still aesthetic.
    Cinematic,
    /// Mixed / hybrid style.
    Mixed,
}

/// A single photography guideline rule (e.g. "always front-light subjects").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "schema", schemars(deny_unknown_fields))]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PhotographyRule {
    /// Short rule statement.
    pub rule: String,
    /// Optional rationale for the rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
}

/// Brand photography guidelines. Captures the rules for how the brand shoots,
/// selects, and treats photographic imagery — independent of individual
/// assets enumerated in `AssetCatalog`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(
    feature = "schema",
    schemars(deny_unknown_fields, extend("title" = "Brand Photography"))
)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
pub struct PhotographyGuidelines {
    /// PathRef of this record (conventionally `brand/photography`).
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["self"])))]
    pub id: crate::common::PathRef,
    /// Display name (e.g. `"KICKGEIST Match-Day Documentary"`).
    pub name: String,
    /// Primary style archetype.
    pub style: PhotographyStyle,
    /// Subject-matter domains the brand photographs (e.g.
    /// `["fans in stadiums", "match-day rituals"]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subject_matter: Vec<String>,
    /// Composition rules (framing, lighting, depth-of-field, symmetry).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub composition_rules: Vec<PhotographyRule>,
    /// Prose description of the colour grade / LUT treatment applied to
    /// imagery post-capture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_treatment: Option<String>,
    /// Things the brand never photographs / never shows (e.g.
    /// `["staged stock imagery", "minors without guardian consent"]`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prohibited: Vec<String>,
    /// PathRefs to representative sample assets from `AssetCatalog`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "schema", schemars(extend("x-corpospec-ref" = ["brand-asset-catalog"])))]
    pub sample_assets: Vec<crate::common::PathRef>,
}
