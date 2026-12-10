use eframe::egui;
use std::io::{BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// Fixed localhost port the provider bridges (scripts/token-speed-bridge) connect to.
const PIPE_PORT: u16 = 47653;

const ACCENT: egui::Color32 = egui::Color32::from_rgb(120, 225, 165);
const GLASS: egui::Color32 = egui::Color32::from_rgba_premultiplied(16, 16, 22, 218);
const GLASS_HOT: egui::Color32 = egui::Color32::from_rgba_premultiplied(26, 28, 36, 234);
const EDGE: egui::Color32 = egui::Color32::from_rgba_premultiplied(255, 255, 255, 30);
const DIM: egui::Color32 = egui::Color32::from_rgba_premultiplied(255, 255, 255, 130);

const ORB_SIZE: egui::Vec2 = egui::vec2(96.0, 96.0);
const PANEL_SIZE: egui::Vec2 = egui::vec2(384.0, 172.0);

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Pipe,
    Simulate,
}

/// Messages the provider bridge can send over the TCP pipe.
enum Msg {
    Tokens(f64),
    Model(String, String),
}

struct TokenSpeedApp {
    total_tokens: f64,
    elapsed: Duration,
    running: bool,
    last_tick: Option<Instant>,
    last_sample: Instant,
    sample_tokens: f64,
    live_rate: f32,
    history: Vec<f32>,
    source: Source,
    provider: Option<String>,
    model: Option<String>,
    rx: Option<mpsc::Receiver<Msg>>,
    expanded: bool,
}

impl Default for TokenSpeedApp {
    fn default() -> Self {
        Self {
            total_tokens: 0.0,
            elapsed: Duration::ZERO,
            running: false,
            last_tick: None,
            last_sample: Instant::now(),
            sample_tokens: 0.0,
            live_rate: 0.0,
            history: Vec::new(),
            source: Source::Pipe,
            provider: None,
            model: None,
            rx: None,
            expanded: false,
        }
    }
}

impl TokenSpeedApp {
    fn with_source(source: Source) -> Self {
        let mut app = Self::default();
        app.source = source;
        app.running = true;
        app.last_tick = Some(Instant::now());
        app.open_source(source);
        app
    }

    fn open_source(&mut self, source: Source) {
        self.rx = None;
        match source {
            Source::Pipe => {
                let (tx, rx) = mpsc::channel::<Msg>();
                start_pipe_listener(tx);
                self.rx = Some(rx);
            }
            Source::Simulate => {
                let (tx, rx) = mpsc::channel::<Msg>();
                thread::spawn(move || {
                    let mut i: u64 = 0;
                    loop {
                        thread::sleep(Duration::from_millis(120));
                        i += 1;
                        if tx.send(Msg::Tokens(fake_tokens(i) as f64)).is_err() {
                            break;
                        }
                    }
                });
                self.rx = Some(rx);
            }
        }
    }

    fn reset(&mut self) {
        self.total_tokens = 0.0;
        self.elapsed = Duration::ZERO;
        self.history.clear();
        self.sample_tokens = 0.0;
        self.live_rate = 0.0;
        self.last_tick = if self.running { Some(Instant::now()) } else { None };
        self.last_sample = Instant::now();
    }
}

/// Listens on 127.0.0.1:PIPE_PORT for bridge connections, forever (retries if busy).
fn start_pipe_listener(tx: mpsc::Sender<Msg>) {
    thread::spawn(move || {
        loop {
            match TcpListener::bind(("127.0.0.1", PIPE_PORT)) {
                Ok(listener) => {
                    for stream in listener.incoming() {
                        match stream {
                            Ok(stream) => {
                                let tx = tx.clone();
                                thread::spawn(move || handle_bridge_connection(stream, tx));
                            }
                            Err(_) => break,
                        }
                    }
                }
                Err(_) => thread::sleep(Duration::from_secs(2)),
            }
        }
    });
}

/// Bridge line protocol:
///   "#model\t<provider>\t<model>"  -> display label
///   "<number>"                     -> token delta (negative numbers correct the total)
fn handle_bridge_connection(stream: TcpStream, tx: mpsc::Sender<Msg>) {
    for line in BufReader::new(stream).lines().flatten() {
        let msg = if let Some(rest) = line.strip_prefix("#model\t") {
            let mut parts = rest.splitn(2, '\t');
            let provider = parts.next().unwrap_or("").to_string();
            let model = parts.next().unwrap_or("").to_string();
            Msg::Model(provider, model)
        } else {
            match line.trim().parse::<f64>() {
                Ok(n) => Msg::Tokens(n),
                Err(_) => continue,
            }
        };
        if tx.send(msg).is_err() {
            break;
        }
    }
}

fn fake_tokens(i: u64) -> i64 {
    let x = i
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((x >> 33) % 26 + 5) as i64
}

fn fmt_count(n: f64) -> String {
    let s = format!("{:.0}", n);
    let bytes: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(*c);
    }
    out
}

fn fmt_duration(d: Duration) -> String {
    let s = d.as_secs();
    format!("{}:{:02}", s / 60, s % 60)
}

fn ellipsize(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn fmt_rate(r: f32) -> String {
    if r > 0.0 && r < 10.0 {
        format!("{:.1}", r)
    } else {
        format!("{:.0}", r)
    }
}

// ---------------------------------------------------------------------------
// Painting helpers — everything is drawn manually so the layout can't be
// stretched by egui's row spacing.

fn orb_badge_rect(r: egui::Rect) -> egui::Rect {
    let c = r.center() + egui::vec2(26.0, -26.0);
    egui::Rect::from_center_size(c, egui::vec2(22.0, 22.0))
}

fn paint_close_badge(p: &egui::Painter, rect: egui::Rect) {
    p.circle_filled(rect.center(), rect.width() * 0.5, egui::Color32::from_black_alpha(150));
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "×",
        egui::FontId::proportional(13.0),
        egui::Color32::from_rgba_premultiplied(255, 255, 255, 210),
    );
}

fn paint_orb(p: &egui::Painter, r: egui::Rect, rate: f32, hot: bool) {
    let c = r.center();
    let rad = r.width() * 0.5 - 2.0;
    let act = (rate / 120.0).clamp(0.0, 1.0);

    p.circle_filled(c, rad, if hot { GLASS_HOT } else { GLASS });
    // activity halo: the ring brightens as generation speeds up
    p.circle_stroke(
        c,
        rad - 1.0,
        egui::Stroke::new(1.4, egui::Color32::from_rgba_premultiplied(120, 225, 165, (55.0 + 170.0 * act) as u8)),
    );
    p.circle_stroke(c, rad - 6.5, egui::Stroke::new(1.0, egui::Color32::from_white_alpha(16)));
    // water-bubble shine
    p.circle_filled(c + egui::vec2(-rad * 0.38, -rad * 0.42), rad * 0.20, egui::Color32::from_white_alpha(24));
    p.circle_filled(c + egui::vec2(-rad * 0.20, -rad * 0.54), rad * 0.09, egui::Color32::from_white_alpha(42));

    let rate_text = fmt_rate(rate);
    let fs = if rate_text.len() > 4 { 14.0 } else if rate_text.len() > 3 { 17.0 } else { 21.0 };
    p.text(
        c + egui::vec2(0.0, -5.0),
        egui::Align2::CENTER_CENTER,
        rate_text,
        egui::FontId::monospace(fs),
        egui::Color32::WHITE,
    );
    p.text(
        c + egui::vec2(0.0, 15.0),
        egui::Align2::CENTER_CENTER,
        "tok/s",
        egui::FontId::proportional(10.0),
        DIM,
    );
}

fn spark_bars(p: &egui::Painter, rect: egui::Rect, values: &[f32]) {
    if values.is_empty() {
        return;
    }
    let max_v = values.iter().cloned().fold(1.0_f32, f32::max);
    let bar_w = rect.width() / values.len() as f32;
    for (i, v) in values.iter().enumerate() {
        let h = ((*v / max_v) * rect.height()).max(1.5);
        let x = rect.left() + i as f32 * bar_w;
        let bar = egui::Rect::from_min_size(
            egui::pos2(x, rect.bottom() - h),
            egui::vec2((bar_w - 0.6).max(0.6), h),
        );
        let fade = 0.30 + 0.70 * (i as f32 / values.len().saturating_sub(1).max(1) as f32);
        let col = egui::Color32::from_rgb(
            (ACCENT.r() as f32 * fade) as u8,
            (ACCENT.g() as f32 * fade) as u8,
            (ACCENT.b() as f32 * fade) as u8,
        );
        p.rect_filled(bar, egui::Rounding::same(1.5), col);
    }
}

fn icon_play(p: &egui::Painter, c: egui::Pos2, s: f32) {
    p.add(egui::Shape::convex_polygon(
        vec![
            c + egui::vec2(-s * 0.34, -s * 0.44),
            c + egui::vec2(-s * 0.34, s * 0.44),
            c + egui::vec2(s * 0.46, 0.0),
        ],
        egui::Color32::from_rgba_premultiplied(255, 255, 255, 225),
        egui::Stroke::NONE,
    ));
}

fn icon_pause(p: &egui::Painter, c: egui::Pos2, s: f32) {
    p.rect_filled(
        egui::Rect::from_center_size(c + egui::vec2(-s * 0.22, 0.0), egui::vec2(s * 0.24, s * 0.8)),
        egui::Rounding::same(1.0),
        egui::Color32::from_rgba_premultiplied(255, 255, 255, 225),
    );
    p.rect_filled(
        egui::Rect::from_center_size(c + egui::vec2(s * 0.22, 0.0), egui::vec2(s * 0.24, s * 0.8)),
        egui::Rounding::same(1.0),
        egui::Color32::from_rgba_premultiplied(255, 255, 255, 225),
    );
}

fn icon_reset(p: &egui::Painter, c: egui::Pos2, s: f32) {
    // circular-arrow: a partial ring with a small arrowhead
    let r = s * 0.42;
    let n = 22;
    let a0 = std::f32::consts::FRAC_PI_4;
    let a1 = std::f32::consts::TAU - std::f32::consts::FRAC_PI_4;
    let stroke = egui::Stroke::new(1.6, egui::Color32::from_rgba_premultiplied(255, 255, 255, 225));
    for i in 0..n {
        let t0 = a0 + (a1 - a0) * (i as f32 / n as f32);
        let t1 = a0 + (a1 - a0) * ((i + 1) as f32 / n as f32);
        p.line_segment(
            [
                c + egui::vec2(t0.cos() * r, t0.sin() * r),
                c + egui::vec2(t1.cos() * r, t1.sin() * r),
            ],
            stroke,
        );
    }
    // arrowhead at the ring's end (top-right)
    let tip = c + egui::vec2(a1.cos() * r, a1.sin() * r);
    p.add(egui::Shape::convex_polygon(
        vec![
            tip + egui::vec2(-s * 0.10, -s * 0.30),
            tip + egui::vec2(s * 0.28, -s * 0.06),
            tip + egui::vec2(-s * 0.16, s * 0.14),
        ],
        egui::Color32::from_rgba_premultiplied(255, 255, 255, 225),
        egui::Stroke::NONE,
    ));
}

fn icon_ring(p: &egui::Painter, c: egui::Pos2, s: f32) {
    p.circle_stroke(c, s * 0.38, egui::Stroke::new(1.6, egui::Color32::from_rgba_premultiplied(255, 255, 255, 225)));
    p.circle_filled(c, s * 0.14, egui::Color32::from_rgba_premultiplied(255, 255, 255, 225));
}

fn paint_panel(p: &egui::Painter, r: egui::Rect, app: &TokenSpeedApp, hover: Option<egui::Pos2>) {
    p.rect_filled(r, egui::Rounding::same(26.0), GLASS);
    p.rect_stroke(
        r.shrink(0.75),
        egui::Rounding::same(26.0),
        egui::Stroke::new(1.0, EDGE),
    );

    // live rate, big and monospaced
    let rate_rect = p.text(
        r.min + egui::vec2(22.0, 20.0),
        egui::Align2::LEFT_TOP,
        fmt_rate(app.live_rate),
        egui::FontId::monospace(30.0),
        egui::Color32::WHITE,
    );
    p.text(
        egui::pos2(rate_rect.max.x + 6.0, rate_rect.min.y + rate_rect.height() - 14.0),
        egui::Align2::LEFT_TOP,
        "tok/s",
        egui::FontId::proportional(12.0),
        DIM,
    );

    // provider · model on the right, right-aligned
    let label = match (&app.provider, &app.model) {
        (Some(pr), Some(m)) => format!("{} · {}", pr, ellipsize(m, 24)),
        _ => "waiting for bridge…".to_string(),
    };
    p.text(
        egui::pos2(r.max.x - 22.0, r.min.y + 26.0),
        egui::Align2::RIGHT_TOP,
        label,
        egui::FontId::proportional(11.0),
        DIM,
    );

    // history sparkline
    spark_bars(p, egui::Rect::from_min_size(r.min + egui::vec2(22.0, 78.0), egui::vec2(216.0, 40.0)), &app.history);

    // totals footer
    p.text(
        r.min + egui::vec2(22.0, 132.0),
        egui::Align2::LEFT_TOP,
        format!("{} tokens · {}", fmt_count(app.total_tokens), fmt_duration(app.elapsed)),
        egui::FontId::proportional(11.0),
        DIM,
    );

    // control icons along the bottom-right: pause/play, reset, collapse-to-orb, close
    let cy = r.max.y - 24.0;
    let icons = [
        (r.max.x - 26.0, '×', false),
        (r.max.x - 60.0, '◉', false),
        (r.max.x - 94.0, '↺', false),
        (r.max.x - 128.0, if app.running { '❚' } else { '▶' }, false),
    ];
    for (x, glyph, _) in icons {
        let c = egui::pos2(x, cy);
        let rect = egui::Rect::from_center_size(c, egui::vec2(26.0, 26.0));
        if hover.map_or(false, |h| rect.contains(h)) {
            p.circle_filled(c, 13.0, egui::Color32::from_white_alpha(24));
        }
        match glyph {
            '×' => { p.text(c, egui::Align2::CENTER_CENTER, "×", egui::FontId::proportional(15.0), egui::Color32::from_rgba_premultiplied(255, 255, 255, 225)); }
            '◉' => icon_ring(p, c, 22.0),
            '↺' => icon_reset(p, c, 22.0),
            '❚' => icon_pause(p, c, 20.0),
            _ => icon_play(p, c, 20.0),
        }
    }
}

impl eframe::App for TokenSpeedApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut got_msg = false;
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                got_msg = true;
                match msg {
                    Msg::Tokens(n) => {
                        self.total_tokens += n;
                        self.sample_tokens += n;
                    }
                    Msg::Model(provider, model) => {
                        self.provider = Some(provider);
                        self.model = Some(model);
                    }
                }
            }
        }
        if got_msg {
            ctx.request_repaint();
        }

        if self.running {
            let now = Instant::now();
            if let Some(last) = self.last_tick {
                self.elapsed += now.duration_since(last);
            }
            self.last_tick = Some(now);
            ctx.request_repaint();
        }

        // Sample the live generation rate every 125ms and smooth it a little.
        if self.running && self.last_sample.elapsed() >= Duration::from_millis(125) {
            let window = self.last_sample.elapsed().as_secs_f32().max(0.001);
            let rate = (self.sample_tokens as f32) / window;
            self.sample_tokens = 0.0;
            self.last_sample = Instant::now();
            self.live_rate = if self.live_rate == 0.0 {
                rate
            } else {
                self.live_rate * 0.5 + rate * 0.5
            };
            self.history.push(self.live_rate);
            if self.history.len() > 120 {
                self.history.remove(0);
            }
        }

        let hover = ctx.input(|i| i.pointer.hover_pos());

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(egui::Color32::TRANSPARENT)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ctx, |ui| {
                let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::hover());
                let r = resp.rect;

                if !self.expanded {
                    let hot = hover.map_or(false, |h| r.contains(h));
                    paint_orb(&painter, r, self.live_rate, hot);
                    let badge = orb_badge_rect(r);
                    if hot {
                        paint_close_badge(&painter, badge);
                    }
                    if ui.interact(r, egui::Id::new("orb_body"), egui::Sense::click()).clicked() {
                        if hover.map_or(false, |h| badge.contains(h)) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        } else {
                            self.expanded = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(PANEL_SIZE));
                        }
                    }
                } else {
                    paint_panel(&painter, r, self, hover);

                    let cy = r.max.y - 24.0;
                    let btn_close = egui::Rect::from_center_size(egui::pos2(r.max.x - 26.0, cy), egui::vec2(26.0, 26.0));
                    let btn_orb = egui::Rect::from_center_size(egui::pos2(r.max.x - 60.0, cy), egui::vec2(26.0, 26.0));
                    let btn_reset = egui::Rect::from_center_size(egui::pos2(r.max.x - 94.0, cy), egui::vec2(26.0, 26.0));
                    let btn_pause = egui::Rect::from_center_size(egui::pos2(r.max.x - 128.0, cy), egui::vec2(26.0, 26.0));

                    // drag anywhere on the panel body (everything above the icon row)
                    let drag = egui::Rect::from_min_max(r.min, egui::pos2(r.max.x, r.max.y - 44.0));
                    if ui.interact(drag, egui::Id::new("panel_drag"), egui::Sense::drag()).dragged() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    if ui.interact(btn_pause, egui::Id::new("btn_pause"), egui::Sense::click()).clicked() {
                        self.running = !self.running;
                        self.last_tick = if self.running { Some(Instant::now()) } else { None };
                    }
                    if ui.interact(btn_reset, egui::Id::new("btn_reset"), egui::Sense::click()).clicked() {
                        self.reset();
                    }
                    if ui.interact(btn_orb, egui::Id::new("btn_orb"), egui::Sense::click()).clicked() {
                        self.expanded = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(ORB_SIZE));
                    }
                    if ui.interact(btn_close, egui::Id::new("btn_close"), egui::Sense::click()).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            });
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let source = if args.iter().any(|a| a == "--simulate") {
        Source::Simulate
    } else {
        Source::Pipe
    };

    let start_expanded = args.iter().any(|a| a == "--panel");
    let start_size = if start_expanded { PANEL_SIZE } else { ORB_SIZE };

    let viewport = egui::ViewportBuilder::default()
        .with_decorations(false)
        .with_always_on_top()
        .with_transparent(true)
        .with_inner_size([start_size.x, start_size.y])
        .with_min_inner_size([ORB_SIZE.x, ORB_SIZE.y]);

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Token Speed Monitor",
        options,
        Box::new(move |_cc| {
            let mut app = TokenSpeedApp::with_source(source);
            app.expanded = start_expanded;
            Ok(Box::new(app))
        }),
    )
}