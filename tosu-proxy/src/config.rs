use config::FileFormat;
use nu_ansi_term::{Color, Style};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{IsTerminal, stdout};
use std::path::Path;
use std::sync::{LazyLock, OnceLock};
use std::time::Instant;
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber, warn};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::ChronoLocal;
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{Layer, fmt};

pub static CONFIG_ENDPOINT_WEBSOCKET: &str = "ws";
pub static CONFIG_ENDPOINT_WEBSOCKET_NO_LYRIC_POINT: &str = "setter";
pub static CONFIG_ENDPOINT_FONT: &str = "font";
pub static CONFIG_ENDPOINT_FONT_LIST: &str = "list";
pub static CONFIG_ENDPOINT_FONT_UPLOAD: &str = "upload";
pub static CONFIG_ENDPOINT_AUDIO_LEN: &str = "audio/len";
pub static CONFIG_ENDPOINT_LYRIC: &str = "lyric";
pub static CONFIG_ENDPOINT_LYRIC_UPLOAD: &str = "upload";
pub static CONFIG_ENDPOINT_STATUS: &str = "status";
pub static CONFIG_ENDPOINT_LYRICS: &str = "lyrics";
pub static CONFIG_ENDPOINT_LYRICS_CURRENT: &str = "current";
pub static CONFIG_ENDPOINT_LYRICS_SEARCH_RESULTS: &str = "search-results";
pub static CONFIG_ENDPOINT_LYRICS_SEARCH: &str = "search";
pub static CONFIG_ENDPOINT_LYRICS_PREVIEW: &str = "preview";
pub static CONFIG_ENDPOINT_LYRICS_SOURCE: &str = "source";
pub static CONFIG_ENDPOINT_LYRICS_OFFSET: &str = "offset";
pub static CONFIG_ENDPOINT_LYRICS_SPEED: &str = "speed";
pub static CONFIG_ENDPOINT_LYRICS_UPLOAD: &str = "upload";
pub static CONFIG_ENDPOINT_LYRICS_TRANSLATION_CHECK: &str = "translation-check";
pub static CONFIG_ENDPOINT_DISPLAY: &str = "display";
pub static CONFIG_ENDPOINT_DISPLAY_CLEAR: &str = "clear";
pub static CONFIG_ENDPOINT_SETTINGS: &str = "settings";
pub static CONFIG_ENDPOINT_BLOCKS: &str = "blocks";
pub static CONFIG_ENDPOINT_CLIENTS: &str = "clients";
pub static CONFIG_ENDPOINT_CLIENTS_BLINK: &str = "blink";
pub static CONFIG_ENDPOINT_CLIENTS_SETTINGS: &str = "settings";
pub static CONFIG_ENDPOINT_CACHE: &str = "cache";
pub static CONFIG_ENDPOINT_CACHE_COUNT: &str = "count";
pub static CONFIG_ENDPOINT_CACHE_CLEANUP: &str = "cleanup";
pub static CONFIG_ENDPOINT_CACHE_CURRENT: &str = "current";
pub static CONFIG_ENDPOINT_CACHE_TTL: &str = "ttl";
pub static CONFIG_ENDPOINT_SERVER_ADDRESSES: &str = "server/addresses";

static CONFIG_PATH: &str = "config.json5";

#[derive(Debug, Deserialize, Serialize)]
pub struct TosuConfig {
    pub url: String,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Config {
    pub server: String,
    #[serde(rename = "log", skip_serializing_if = "Option::is_none")]
    pub log_level: Option<String>,
    pub port: u16,
    pub database: String,
    #[serde(
        default,
        alias = "lyricCacheTtlHours",
        alias = "lyriccachettlhours",
        skip_serializing_if = "Option::is_none"
    )]
    pub lyric_cache_ttl_hours: Option<i64>,
    #[serde(
        alias = "openConsole",
        alias = "openconsole",
        skip_serializing_if = "Option::is_none"
    )]
    pub open_console: Option<bool>,
    pub tosu: Option<TosuConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: "0.0.0.0".to_string(),
            log_level: None,
            port: 41280,
            database: "sqlite://lyric.db?mode=rwc".to_string(),
            lyric_cache_ttl_hours: None,
            open_console: Some(true),
            tosu: Some(TosuConfig {
                url: "ws://127.0.0.1:24050/websocket/v2".to_string(),
            }),
        }
    }
}

static LOG_START: OnceLock<Instant> = OnceLock::new();

const SOURCE_COLOR: Color = Color::Rgb(255, 102, 170);
const TOSU_COLOR: Color = Color::Fixed(12);
const TIME_COLOR: Color = Color::Rgb(170, 170, 170);

impl Config {
    pub fn init_logger(&self) -> Option<WorkerGuard> {
        let mut warn_message = Vec::new();
        LOG_START.get_or_init(Instant::now);

        let level = self
            .log_level
            .as_ref()
            .map(|s| match s.trim().to_lowercase().as_str() {
                "" => LevelFilter::OFF,
                "off" => LevelFilter::OFF,
                "error" => LevelFilter::ERROR,
                "warn" => LevelFilter::WARN,
                "info" => LevelFilter::INFO,
                "debug" => LevelFilter::DEBUG,
                "trace" => LevelFilter::TRACE,
                _ => {
                    warn_message.push(format!(
                        "未知日志级别 '{}', 仅支持 error, warn, info, debug, trace, off",
                        s
                    ));
                    warn_message.push("默认控制台级别为 warn".to_string());
                    LevelFilter::WARN
                }
            });

        let (writer, guard) = RollingFileAppender::builder()
            .rotation(Rotation::DAILY)
            .filename_prefix("lyric.app.log")
            .build("logs")
            .inspect_err(|err| warn_message.push(format!("无法创建日志文件: {err}")))
            .ok()
            .map(tracing_appender::non_blocking)
            .unzip();
        let file_layer = writer.map(|file_writer| {
            fmt::layer()
                .with_timer(ChronoLocal::new("%Y-%m-%d %H:%M:%S%.3f".to_string()))
                .with_target(false)
                .with_thread_ids(true)
                .with_file(true)
                .with_line_number(true)
                .with_ansi(false)
                .with_writer(file_writer)
                .with_filter(level.unwrap_or(LevelFilter::WARN))
        });

        let console_layer = fmt::layer()
            .event_format(SourceFormat {
                ansi: ansi_enabled(),
            })
            .with_writer(stdout)
            .with_filter(level.unwrap_or(LevelFilter::INFO));

        tracing_subscriber::registry()
            .with(console_layer)
            .with(file_layer)
            .init();

        for i in warn_message {
            warn!("{i}");
        }
        guard
    }
}

fn elapsed() -> String {
    let duration = LOG_START.get().map(Instant::elapsed).unwrap_or_default();
    let seconds = duration.as_secs();
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        seconds / 3600,
        (seconds % 3600) / 60,
        seconds % 60,
        duration.subsec_millis()
    )
}

#[derive(Default)]
struct Message {
    text: String,
    raw: bool,
}

impl Message {
    fn as_str(&self) -> &str {
        if self.raw {
            return &self.text;
        }
        self.text.trim_matches('"')
    }
}

impl Visit for Message {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() != "message" {
            return;
        }
        self.text = value.to_owned();
        self.raw = true;
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() != "message" {
            return;
        }
        self.text = format!("{value:?}");
        self.raw = false;
    }
}

struct SourceFormat {
    ansi: bool,
}

impl SourceFormat {
    fn style(&self, color: Color) -> Style {
        if self.ansi {
            return color.normal();
        }
        Style::default()
    }

    fn prefix(&self, target: &str, level: &Level, stamp: &str) -> String {
        let separator = if self.ansi { "│" } else { "|" };
        if target == "tosu" {
            let style = self.style(TOSU_COLOR);
            return format!("{} {}", style.paint("tosu  "), style.paint(separator));
        }

        let level_color = match *level {
            Level::ERROR => Color::Rgb(255, 85, 85),
            Level::WARN => Color::Rgb(255, 184, 108),
            _ => Color::Rgb(80, 250, 123),
        };
        let source_style = self.style(SOURCE_COLOR);
        let level_separator = if self.ansi { "┃" } else { "  |" };
        format!(
            "{} {}         {}  {} ",
            source_style.paint("lyrics"),
            source_style.paint(separator),
            self.style(level_color).paint(level_separator),
            self.style(TIME_COLOR).paint(stamp),
        )
    }
}

impl<S, N> FormatEvent<S, N> for SourceFormat
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        _ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> std::fmt::Result {
        let metadata = event.metadata();
        let mut message = Message::default();
        event.record(&mut message);
        let prefix = self.prefix(metadata.target(), metadata.level(), &elapsed());

        for line in message.as_str().split('\n') {
            writeln!(writer, "{prefix} {line}")?;
        }
        Ok(())
    }
}

fn ansi_enabled() -> bool {
    #[cfg(windows)]
    {
        stdout().is_terminal() && nu_ansi_term::enable_ansi_support().is_ok()
    }
    #[cfg(not(windows))]
    {
        stdout().is_terminal()
    }
}

pub static GLOBAL_CONFIG: LazyLock<Config> = LazyLock::new(load_config);

fn load_config() -> Config {
    let config_path = Path::new(CONFIG_PATH);
    if !config_path.try_exists().expect("无法检查 config.json5") {
        let file = fs::File::create_new(config_path).expect("无法创建 config.json5");
        let config = Config::default();
        serde_json::to_writer_pretty(file, &config).expect("无法写入 config.json5");
        return config;
    }

    config::Config::builder()
        .add_source(config::File::new(CONFIG_PATH, FileFormat::Json5))
        .set_default("server", "0.0.0.0")
        .and_then(|b| b.set_default("port", 41280))
        .and_then(|b| b.set_default("database", "sqlite://lyric.db?mode=rwc"))
        .and_then(|b| b.build())
        .and_then(|c| c.try_deserialize::<Config>())
        .expect("配置加载失败")
}
