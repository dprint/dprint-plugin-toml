use super::configuration::resolve_config;
use super::configuration::Configuration;
use super::format_range::format_text_range;
use super::format_text::format_text;

use dprint_core::configuration::ConfigKeyMap;
use dprint_core::configuration::GlobalConfiguration;
use dprint_core::generate_plugin_code;
use dprint_core::plugins::decode_file_bytes;
use dprint_core::plugins::CheckConfigUpdatesMessage;
use dprint_core::plugins::ConfigChange;
use dprint_core::plugins::FileEncoding;
use dprint_core::plugins::FileMatchingInfo;
use dprint_core::plugins::FormatError;
use dprint_core::plugins::FormatResult;
use dprint_core::plugins::PluginInfo;
use dprint_core::plugins::PluginResolveConfigurationResult;
use dprint_core::plugins::SyncFormatRequest;
use dprint_core::plugins::SyncHostFormatRequest;
use dprint_core::plugins::SyncPluginHandler;

struct TomlPluginHandler;

impl SyncPluginHandler<Configuration> for TomlPluginHandler {
  fn resolve_config(&mut self, config: ConfigKeyMap, global_config: &GlobalConfiguration) -> PluginResolveConfigurationResult<Configuration> {
    let config = resolve_config(config, global_config);
    PluginResolveConfigurationResult {
      config: config.config,
      diagnostics: config.diagnostics,
      file_matching: FileMatchingInfo {
        file_extensions: vec!["toml".to_string()],
        file_names: vec![],
        additive: false,
      },
    }
  }

  fn check_config_updates(&self, _message: CheckConfigUpdatesMessage) -> Result<Vec<ConfigChange>, FormatError> {
    Ok(Vec::new())
  }

  fn plugin_info(&mut self) -> PluginInfo {
    let version = env!("CARGO_PKG_VERSION").to_string();
    PluginInfo {
      name: env!("CARGO_PKG_NAME").to_string(),
      version: version.clone(),
      config_key: "toml".to_string(),
      help_url: "https://dprint.dev/plugins/toml".to_string(),
      config_schema_url: format!("https://plugins.dprint.dev/dprint/dprint-plugin-toml/{}/schema.json", version),
      update_url: Some("https://plugins.dprint.dev/dprint/dprint-plugin-toml/latest.json".to_string()),
      supports_range_formatting: true,
      skip_stable_format: false,
    }
  }

  fn license_text(&mut self) -> String {
    std::str::from_utf8(include_bytes!("../LICENSE")).unwrap().into()
  }

  fn format(&mut self, request: SyncFormatRequest<Configuration>, _format_with_host: impl FnMut(SyncHostFormatRequest) -> FormatResult) -> FormatResult {
    let (file_text, encoding) = decode_file_bytes(request.file_bytes)?;
    let range = request.range.map(|range| encoding.text_range(&file_text, range));
    // formatting the whole file removes a UTF-8 byte order mark, but formatting a range
    // only changes the range
    let removes_utf8_bom = range.is_none() && encoding == FileEncoding::Utf8Bom;
    let result = match range {
      Some(range) => format_text_range(request.file_path, &file_text, range, request.config, request.arena_pool),
      None => format_text(request.file_path, &file_text, request.config, request.arena_pool),
    }
    .map_err(FormatError::new)?;
    if removes_utf8_bom {
      // the file changes even when the text is already formatted, since the mark is removed
      return Ok(Some(FileEncoding::Utf8.encode(result.unwrap_or(file_text))));
    }
    Ok(result.map(|file_text| encoding.encode(file_text)))
  }
}

generate_plugin_code!(TomlPluginHandler, TomlPluginHandler);
