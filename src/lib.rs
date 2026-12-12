//! Salesforce Apex language plugin for Biome and dprint.
pub mod apexdoc;
pub mod ast;
mod format;
mod lint;
mod syntax;
pub use format::format_text;
pub use syntax::parse;

use dprint_core::configuration::{
    ConfigKeyMap, GlobalConfiguration, NewLineKind, get_unknown_property_diagnostics, get_value,
};
use dprint_core::plugins::{
    CheckConfigUpdatesMessage, ConfigChange, FileMatchingInfo, FormatError, FormatResult,
    PluginInfo, PluginResolveConfigurationResult, SyncFormatRequest, SyncHostFormatRequest,
    SyncPluginHandler,
};

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Configuration {
    pub indent_width: u8,
    pub line_width: u32,
    pub use_tabs: bool,
    pub new_line_kind: NewLineKind,
    pub format_apex_doc: bool,
}
impl Default for Configuration {
    fn default() -> Self {
        Self {
            indent_width: 2,
            line_width: 100,
            use_tabs: false,
            new_line_kind: NewLineKind::LineFeed,
            format_apex_doc: true,
        }
    }
}

#[derive(Default)]
pub struct Apex;
impl SyncPluginHandler<Configuration> for Apex {
    fn resolve_config(
        &mut self,
        mut raw: ConfigKeyMap,
        global: &GlobalConfiguration,
    ) -> PluginResolveConfigurationResult<Configuration> {
        let mut diagnostics = vec![];
        let defaults = Configuration::default();
        let config = Configuration {
            indent_width: get_value(
                &mut raw,
                "indentWidth",
                global.indent_width.unwrap_or(defaults.indent_width),
                &mut diagnostics,
            )
            .min(24),
            line_width: get_value(
                &mut raw,
                "lineWidth",
                global.line_width.unwrap_or(defaults.line_width),
                &mut diagnostics,
            ),
            use_tabs: get_value(
                &mut raw,
                "useTabs",
                global.use_tabs.unwrap_or(false),
                &mut diagnostics,
            ),
            new_line_kind: get_value(
                &mut raw,
                "newLineKind",
                global.new_line_kind.unwrap_or(defaults.new_line_kind),
                &mut diagnostics,
            ),
            format_apex_doc: get_value(&mut raw, "formatApexDoc", true, &mut diagnostics),
        };
        diagnostics.extend(get_unknown_property_diagnostics(raw));
        PluginResolveConfigurationResult {
            config,
            diagnostics,
            file_matching: FileMatchingInfo {
                file_extensions: ["cls", "trigger", "apex", "soql", "sosl"]
                    .map(String::from)
                    .into(),
                file_names: vec![],
                additive: false,
            },
        }
    }
    fn plugin_info(&mut self) -> PluginInfo {
        PluginInfo {
            name: env!("CARGO_PKG_NAME").into(),
            version: env!("CARGO_PKG_VERSION").into(),
            config_key: "apex".into(),
            help_url: concat!(env!("CARGO_PKG_REPOSITORY"), "#formatting").into(),
            config_schema_url:
                "https://raw.githubusercontent.com/metalshark/dprint-plugin-apex/main/schema.json"
                    .into(),
            update_url: None,
            supports_range_formatting: false,
            skip_stable_format: false,
        }
    }
    fn license_text(&mut self) -> String {
        concat!(
            include_str!("../LICENSE-MIT"),
            "\n",
            include_str!("../LICENSE-APACHE"),
            "\n",
            include_str!("../THIRD_PARTY_NOTICES.md")
        )
        .into()
    }
    fn check_config_updates(
        &self,
        _: CheckConfigUpdatesMessage,
    ) -> Result<Vec<ConfigChange>, FormatError> {
        Ok(vec![])
    }
    fn format(
        &mut self,
        req: SyncFormatRequest<Configuration>,
        _: impl FnMut(SyncHostFormatRequest) -> FormatResult,
    ) -> FormatResult {
        if req.range.is_some() {
            return Ok(None);
        }
        if req.token.is_cancelled() {
            return Err(FormatError::new("Formatting cancelled"));
        }
        let source = String::from_utf8(req.file_bytes)?;
        let out = format_text(&source, syntax::extension(req.file_path), req.config)
            .map_err(FormatError::new)?;
        Ok((out != source).then(|| out.into_bytes()))
    }
}
biome_plugin_sdk::generate_plugin_code!(Apex, Apex, Configuration; debug_tree);
