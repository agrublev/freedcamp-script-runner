//! Fixtures for the prompt screen tests: one app and one screen per kind.

use fsr::ui::prompt::{
    App, Choice, Confirm, ConfirmScreen, MultiScreen, SelectScreen, Text, TextScreen,
};
use fsr::ui::theme::{ColorLevel, Theme};
use fsr::ui::{Input, Picker};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

pub const TC: Theme = Theme::new(ColorLevel::TrueColor);
pub const LEVELS: [ColorLevel; 4] = [
    ColorLevel::None,
    ColorLevel::Ansi16,
    ColorLevel::Ansi256,
    ColorLevel::TrueColor,
];
/// An obviously fake key typed into the secret screen.
pub const FAKE_SECRET: &str = "fake-KEY-for-tests-42";

pub fn clock() -> String {
    "12:18:19".into()
}

pub fn app_with(theme: Theme) -> App {
    App::new("Encryption")
        .icon("🔐")
        .tip("files are locked with your secret key")
        .status("2 files set up")
        .project("demo", "~/demo")
        .version("7.7.12")
        .command("fsr encryption")
        .theme(theme)
        .clock(clock)
}

pub fn app() -> App {
    app_with(TC)
}

pub fn choices() -> Vec<Choice> {
    vec![
        Choice::new("encrypt")
            .icon("🔒")
            .summary("Turn plain files into .encrypted files")
            .detail("Reads every configured file, locks it with your secret key and writes <file>.encrypted next to it.")
            .hotkey('e')
            .command("fsr encryption encrypt"),
        Choice::new("decrypt")
            .icon("🔓")
            .summary("Turn .encrypted files back into plain files")
            .detail("Unlocks every <file>.encrypted with your secret key.")
            .hotkey('d')
            .command("fsr encryption decrypt"),
    ]
}

pub fn select_with(theme: Theme) -> SelectScreen {
    SelectScreen::new(app_with(theme), "Which direction?", choices(), 0)
}

pub fn confirm_spec() -> Confirm {
    Confirm::new("Add git tag?").default(false).detail([
        "The version in package.json becomes 1.2.4.",
        "A tag v1.2.4 is created when you answer Yes.",
    ])
}

pub fn confirm_with(theme: Theme) -> ConfirmScreen {
    ConfirmScreen::new(app_with(theme), confirm_spec())
}

pub fn danger_with(theme: Theme) -> ConfirmScreen {
    let c = Confirm::new("Overwrite secrets.json?")
        .danger(true)
        .default(true)
        .esc_no()
        .detail(["secrets.json already exists and will be replaced."]);
    ConfirmScreen::new(app_with(theme), c)
}

pub fn text_spec() -> Text {
    Text::new("Folder to deploy")
        .default("./dist")
        .placeholder("./build")
        .warn("DO NOT MAKE CHANGES IN DEV!")
        .help("The folder is uploaded as it is now.")
        .command("fsr plugin:deployment {}")
}

pub fn text_with(theme: Theme) -> TextScreen {
    TextScreen::new(app_with(theme), text_spec())
}

pub fn secret_with(theme: Theme) -> TextScreen {
    let mut s = TextScreen::secret(
        app_with(theme),
        "Secret key",
        "The same key as the pass app. It is never stored.\nSet FSR_SECRET to skip this screen.",
    );
    for c in FAKE_SECRET.chars() {
        s.handle(Input::Char(c), Rect::new(0, 0, 100, 30));
    }
    s
}

pub fn multi_items() -> Vec<String> {
    [
        "notes.md",
        "src/new_module.rs",
        "assets/🎨 logo.png",
        "docs/guide.md",
        "tmp.txt",
    ]
    .map(String::from)
    .to_vec()
}

pub fn multi_with(theme: Theme) -> MultiScreen {
    MultiScreen::new(
        app_with(theme),
        "Select untracked files to include in this commit",
        multi_items(),
        &[1, 2],
    )
}

/// Render into a plain buffer (faster than a Terminal for sweeps).
pub fn render_buf<P: Picker>(p: &mut P, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut b = Buffer::empty(area);
    p.render(area, &mut b);
    b
}
