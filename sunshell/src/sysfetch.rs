use core::fmt::{self, Write};
use sunlight_tui::{
    formatting::{active_cells, ratio, Bytes, Duration, Text},
    icons::{Icon, IconMode, MaterialV1, SymbolProfile},
    output::{ColorMode, Depth, Output},
    theme::Role,
    width::{cells, prefix},
};
mod logo;
use logo::Logo;

#[cfg(test)]
mod tests {
    use alloc::string::String;
    use super::*;

    fn sample(columns: u16, depth: Depth, args: &[&str], terminal: bool) -> String {
        let data = Snapshot {
            user: "private-user",
            host: "private-host",
            source: Some("build-private"),
            arch: "x86_64",
            cpu: "An unusually long processor description 3.50 GHz",
            memory: Some((677 << 20, 3555 << 20)),
            swap: Some((0, 0)),
            ip: Some(([192, 0, 2, 1], 24)),
            dns: &[[192, 0, 2, 2]],
            ..Default::default()
        };
        let opts = Options::parse(args).unwrap();
        let mut buf = String::new();
        render(
            &mut buf,
            opts,
            Output::resolve(opts.color, terminal, columns, depth, false),
            false,
            &data,
        )
        .unwrap();
        buf
    }

    #[test]
    fn layouts_fit_and_reset() {
        for columns in [54, 80, 97, 100, 120, 139, 160] {
            for depth in [Depth::Rgb, Depth::Indexed, Depth::Ansi, Depth::Plain] {
                for args in [
                    "--full",
                    "--compact",
                    "--ascii",
                    "--logo-only",
                    "--no-logo",
                    "--privacy",
                ] {
                    let text = sample(columns, depth, &[args], true);
                    assert!(text.len() < 16384);
                    for line in text.lines() {
                        let mut parts = line.split("\x1b[");
                        let mut visible = String::from(parts.next().unwrap());
                        for part in parts {
                            visible.push_str(part.split_once('m').unwrap().1)
                        }
                        assert!(cells(&visible) < columns as usize, "{columns} {visible}");
                    }
                }
            }
        }
    }

    #[test]
    fn privacy_and_plain_dominate() {
        let text = sample(
            80,
            Depth::Rgb,
            &[
                "--privacy",
                "--full",
                "--plain",
                "--color=always",
                "--logo-only",
            ],
            true,
        );
        assert!(!text.contains("private") && !text.contains("192.0.") && !text.contains('\x1b'));
        assert!(text.contains("677 / 3555 MiB (19%)") && text.contains("Swap: disabled"));
        assert_eq!(
            sample(80, Depth::Rgb, &[], false),
            sample(80, Depth::Rgb, &["--plain"], true)
        );
        assert!(Options::parse(&["--unsupported"]).is_none());
    }

    #[test]
    fn reports_scheduler_policy() {
        let mut data = Snapshot {
            os: "SunlightOS",
            kernel: "SunlightX 0.1",
            scheduler: Some("EEVDF"),
            arch: "x86_64",
            ..Default::default()
        };
        let opts = Options::parse(&["--plain"]).unwrap();
        let mut buf = String::new();
        render(
            &mut buf,
            opts,
            Output::resolve(opts.color, false, 80, Depth::Plain, false),
            false,
            &data,
        )
        .unwrap();
        assert!(buf.contains("Scheduler: EEVDF"));
        data.scheduler = Some("RR");
        buf.clear();
        render(
            &mut buf,
            opts,
            Output::resolve(opts.color, false, 80, Depth::Plain, false),
            false,
            &data,
        )
        .unwrap();
        assert!(buf.contains("Scheduler: RR"));
    }
}
pub const HELP: &str = "sysfetch [options]  Show local system information
  --compact | --full    Brief or extended (network)
  --ascii               Classic sun and ASCII marks
  --no-logo | --logo-only
  --plain               Script output without styling
  --privacy             Hide identity and network
  --color=auto|always|never
  --icons=auto|always|never
  --help                Show this help
Last choice wins; plain and privacy take priority.
";

#[derive(Default, Clone, Copy, PartialEq)]
pub enum Art {
    #[default]
    Auto,
    Off,
    Only,
}
#[derive(Clone, Copy)]
pub struct Options {
    pub compact: bool,
    pub full: bool,
    pub privacy: bool,
    pub plain: bool,
    pub ascii: bool,
    pub art: Art,
    pub color: ColorMode,
    pub icons: IconMode,
}
impl Options {
    pub fn parse(args: &[&str]) -> Option<Self> {
        let mut opts = Self {
            compact: false,
            full: false,
            privacy: false,
            plain: false,
            ascii: false,
            art: Art::Auto,
            color: ColorMode::Auto,
            icons: IconMode::Auto,
        };
        for arg in args {
            match *arg {
                "--compact" | "--full" => {
                    opts.compact = *arg == "--compact";
                    opts.full = !opts.compact
                }
                "--privacy" => opts.privacy = true,
                "--ascii" => opts.ascii = true,
                "--plain" => opts.plain = true,
                "--no-logo" => opts.art = Art::Off,
                "--logo-only" => opts.art = Art::Only,
                _ => {
                    if let Some(mode) = ColorMode::parse(arg) {
                        opts.color = mode
                    } else {
                        opts.icons = IconMode::parse(arg)?
                    }
                }
            }
        }
        if opts.plain {
            opts.color = ColorMode::Never;
            opts.icons = IconMode::Never;
            opts.art = Art::Off
        }
        Some(opts)
    }
}
#[derive(Default)]
pub struct Snapshot<'a> {
    pub user: &'a str,
    pub host: &'a str,
    pub arch: &'a str,
    pub os: &'a str,
    pub kernel: &'a str,
    pub scheduler: Option<&'a str>,
    pub source: Option<&'a str>,
    pub uptime: u64,
    pub cpu: &'a str,
    pub threads: u32,
    pub memory: Option<(u64, u64)>,
    pub swap: Option<(u64, u64)>,
    pub display: Option<(u32, u32, &'a str)>,
    pub desktop: Option<&'a str>,
    pub terminal: Option<&'a str>,
    pub font: Option<&'a str>,
    pub theme: Option<&'a str>,
    pub interface: Option<&'a str>,
    pub state: Option<&'a str>,
    pub ip: Option<([u8; 4], u8)>,
    pub dns: &'a [[u8; 4]],
}

fn colored(output: Output) -> bool {
    matches!(output.depth, Depth::Rgb | Depth::Indexed | Depth::Ansi)
}
struct Panel<'a, W> {
    out: &'a mut W,
    output: Output,
    logo: Logo,
    row: usize,
    margin: usize,
    width: usize,
    opts: Options,
    role: Role,
    icons: bool,
    script: bool,
}
impl<W: Write> Panel<'_, W> {
    fn start(&mut self) -> fmt::Result {
        write!(self.out, "{:width$}", "", width = self.margin)?;
        self.logo.draw(self.out, self.row, self.output)?;
        if self.logo.width() > 0 {
            self.out.write_str("   ")?
        }
        self.row += 1;
        Ok(())
    }
    fn section(&mut self, title: &str, role: Role) -> fmt::Result {
        self.role = role;
        if self.script || self.opts.compact {
            return Ok(());
        }
        self.start()?;
        writeln!(self.out)?;
        self.start()?;
        let bar = if self.opts.ascii { "-" } else { "─" };
        write!(self.out, "{} ", self.output.style(Role::Accent, title))?;
        let mut rule = Text::<180>::new();
        for _ in title.len() + 1..self.width {
            rule.write_str(bar)?
        }
        writeln!(
            self.out,
            "{}",
            self.output.style(Role::Border, rule.as_str())
        )?;
        Ok(())
    }
    fn field(&mut self, icon: Icon, name: &str, value: impl fmt::Display) -> fmt::Result {
        let mut text = Text::<512>::new();
        write!(text, "{value}")?;
        self.value(icon, name, text.as_str(), None)
    }
    fn value(&mut self, icon: Icon, name: &str, value: &str, bp: Option<u16>) -> fmt::Result {
        self.start()?;
        let out = &mut self.out;
        let value = clean(value);
        if self.script {
            return writeln!(out, "{name}: {value}");
        }
        let mark = if self.icons {
            MaterialV1
                .symbol(icon)
                .map(|symbol| symbol.glyph)
                .unwrap_or('*')
        } else if self.opts.ascii {
            '-'
        } else {
            '+'
        };
        write!(
            out,
            "{} ",
            self.output
                .style(self.role, format_args!("{mark} {name:<10}"))
        )?;
        self.wrap(value, 13)?;
        if let Some(percent) = bp {
            let pad = 15usize.saturating_sub(cells(value));
            let width = self
                .width
                .saturating_sub(13 + cells(value) + pad + 7)
                .min(13);
            if width >= 5 {
                let active = active_cells(percent, width as u16) as usize;
                let mut filled = Text::<48>::new();
                let mut empty = Text::<48>::new();
                for index in 0..width {
                    let glyph = if self.opts.ascii {
                        if index < active {
                            '#'
                        } else {
                            '-'
                        }
                    } else if colored(self.output) {
                        '─'
                    } else if index < active {
                        '█'
                    } else {
                        '─'
                    };
                    if index < active {
                        filled.write_char(glyph)?
                    } else {
                        empty.write_char(glyph)?
                    }
                }
                write!(
                    self.out,
                    "{:pad$} {}{} {:>3}%",
                    "",
                    self.output.style(Role::Success, filled.as_str()),
                    self.output.style(Role::Border, empty.as_str()),
                    (percent + 50) / 100
                )?;
            } else {
                if cells(value) + 18 > self.width {
                    writeln!(self.out)?;
                    self.start()?;
                    self.out.write_str("             ")?
                }
                write!(self.out, " {}%", (percent + 50) / 100)?;
            }
        }
        writeln!(self.out)
    }
    fn wrap(&mut self, mut value: &str, indent: usize) -> fmt::Result {
        while !value.is_empty() {
            let part = prefix(value, self.width - indent);
            if part.is_empty() {
                return Err(fmt::Error);
            }
            self.out.write_str(part)?;
            value = &value[part.len()..];
            if !value.is_empty() {
                writeln!(self.out)?;
                self.start()?;
                write!(self.out, "{:indent$}", "")?
            }
        }
        Ok(())
    }
    fn resource(&mut self, icon: Icon, name: &str, pair: Option<(u64, u64)>) -> fmt::Result {
        let Some((used, total)) = pair else {
            return self.field(icon, name, "N/A");
        };
        if total == 0 && used == 0 && name == "Swap" {
            return self.field(icon, name, "disabled");
        }
        let Some(bp) = ratio(Some(used), Some(total)) else {
            return self.field(icon, name, "N/A");
        };
        let mut text = Text::<80>::new();
        if total < 1 << 40 && total >= 1 << 20 && (used == 0 || used >= 1 << 20) {
            write!(text, "{} / {} MiB", used >> 20, total >> 20)?
        } else {
            write!(text, "{} / {}", Bytes(Some(used)), Bytes(Some(total)))?
        }
        if self.script {
            write!(text, " ({}%)", (bp + 50) / 100)?
        }
        self.value(icon, name, text.as_str(), Some(bp))
    }
}
fn clean(value: &str) -> &str {
    if value.is_empty() || value.chars().any(char::is_control) {
        "N/A"
    } else {
        value
    }
}
pub fn render(
    out: &mut impl Write,
    opts: Options,
    output: Output,
    icons: bool,
    data: &Snapshot,
) -> fmt::Result {
    let cols = usize::from(output.columns).saturating_sub(1);
    let script = opts.plain || (!output.terminal && opts.color != ColorMode::Always) || cols < 28;
    let only = opts.art == Art::Only;
    let logo =
        if opts.art == Art::Off || cols < 21 || (!only && (script || cols < 72 || opts.compact)) {
            Logo::None
        } else if opts.ascii {
            Logo::Classic
        } else if cols >= if only { 39 } else { 91 } {
            Logo::Large
        } else {
            Logo::Small
        };
    if only {
        for row in 0..logo.height() {
            logo.draw(out, row, output)?;
            writeln!(out)?
        }
        return Ok(());
    }
    let left = if logo.width() > 0 {
        logo.width() + 3
    } else {
        0
    };
    let width = (cols - left).min(56);
    let margin = if script || left == 0 {
        0
    } else {
        ((cols - left - width) / 2).min(6)
    };
    let mut panel = Panel {
        out,
        output,
        logo,
        row: 0,
        margin,
        width,
        opts,
        role: Role::Info,
        icons: icons && !opts.ascii,
        script,
    };
    if script {
        if !opts.privacy {
            panel.field(Icon::User, "User", data.user)?;
            panel.field(Icon::Computer, "Hostname", data.host)?
        }
        panel.field(Icon::Computer, "Machine", data.arch)?;
    } else {
        panel.start()?;
        let mut title = Text::<256>::new();
        if opts.privacy {
            title.write_str("SYSTEM INFO")?
        } else {
            write!(title, "{}@{}", clean(data.user), clean(data.host))?
        }
        let size = cells(title.as_str()) + cells(data.arch);
        if size < width {
            writeln!(
                panel.out,
                "{}{:gap$}{}",
                output.style(Role::Accent, title.as_str()),
                "",
                output.style(Role::Muted, data.arch),
                gap = width - size
            )?;
        } else {
            panel.wrap(title.as_str(), 0)?;
            writeln!(panel.out)?;
            panel.start()?;
            writeln!(panel.out, "{}", data.arch)?;
        }
    }
    panel.section("SYSTEM", Role::Info)?;
    panel.field(Icon::Sunlight, "OS", data.os)?;
    panel.field(Icon::Computer, "Kernel", data.kernel)?;
    panel.field(
        Icon::Settings,
        "Scheduler",
        data.scheduler.unwrap_or("unknown"),
    )?;
    panel.field(Icon::Clock, "Uptime", Duration(Some(data.uptime)))?;
    if opts.full && !opts.privacy {
        if let Some(source) = data.source {
            panel.field(Icon::Git, "Source", source)?
        }
    }
    panel.section("HARDWARE", Role::Success)?;
    panel.field(Icon::Cpu, "CPU", data.cpu.trim())?;
    panel.field(Icon::Settings, "Threads", data.threads)?;
    if let Some((width, height, backend)) = data.display {
        panel.field(
            Icon::Display,
            "Display",
            format_args!("{width} x {height}  {backend}"),
        )?;
    }
    panel.resource(Icon::Memory, "Memory", data.memory)?;
    panel.resource(Icon::Storage, "Swap", data.swap)?;
    panel.section("SESSION", Role::Media)?;
    if let Some(desktop) = data.desktop {
        panel.field(Icon::Computer, "Desktop", desktop)?
    }
    if data.display.is_some() {
        panel.field(Icon::Service, "WM", "display_server")?
    }
    panel.field(Icon::Shell, "Shell", env!("CARGO_PKG_NAME"))?;
    for (icon, name, value) in [
        (Icon::Terminal, "Terminal", data.terminal),
        (Icon::Font, "Font", data.font),
        (Icon::Theme, "Theme", data.theme),
    ] {
        if let Some(value) = value {
            panel.field(icon, name, value)?
        }
    }
    if opts.full && !opts.privacy {
        panel.section("NETWORK", Role::Link)?;
        panel.field(Icon::Network, "Interface", data.interface.unwrap_or("N/A"))?;
        panel.field(Icon::Link, "Link", data.state.unwrap_or("N/A"))?;
        if let Some((addr, mask)) = data.ip {
            panel.field(
                Icon::Network,
                "IP",
                format_args!("{}/{mask}", core::net::Ipv4Addr::from(addr)),
            )?
        } else {
            panel.field(Icon::Network, "IP", "N/A")?
        }
        if data.dns.is_empty() {
            panel.field(Icon::Network, "DNS", "N/A")?
        }
        for addr in data.dns {
            panel.field(Icon::Network, "DNS", core::net::Ipv4Addr::from(*addr))?
        }
    }
    if colored(output) && !script && !opts.compact {
        panel.start()?;
        writeln!(panel.out)?;
        for base in [40, 100] {
            panel.start()?;
            for index in 0..8 {
                write!(panel.out, "\x1b[{}m  \x1b[0m ", base + index)?
            }
            writeln!(panel.out)?;
        }
    }
    while panel.row < logo.height() {
        panel.start()?;
        writeln!(panel.out)?
    }
    Ok(())
}
