//! Arguments definition and shell completion & man page generation

use anyhow::Context;
use clap::{Command, CommandFactory, Parser, Subcommand, ValueHint};
use clap_complete::{Generator, Shell, generate};
use clap_mangen::Man;
use clap_mangen::roff::{Roff, bold, roman};
use std::io;
use std::path::PathBuf;

// Arguments and help message
#[derive(Parser)]
#[command(
    author,
    version,
    about = "A simple CLI & TUI tool to display, download and save man pages as PDF files.",
    long_about = "A simple CLI & TUI tool to display, download and save man pages as PDF files.

Run `manora` to open a TUI menu that allows searching through local man pages,
downloading man pages from <https://manned.org>, and displaying them as PDF files.

Alternatively, specify the man page to open as an argument (e.g. `manora ls`).
If the specified man page cannot be found locally, Manora offers to download it from <https://manned.org>.",
    after_help = "For more information, see the manora(1) man page.",
    help_template = "{about}

{usage-heading} {usage}

{all-args} {after-help}"
)]
pub struct Args {
    #[arg(
        short = 'm',
        long,
        help = "Open a TUI menu that allows searching through local man pages,\ndownloading man pages from <https://manned.org>,\nand displaying them as PDF files (default operation)"
    )]
    pub menu: bool,

    #[arg(
        short = 's',
        long,
        help = "Save <man page> into the <file> PDF file;\nif <file> isn't specified, save it to a \"man_<man page>.pdf\" file in the current directory;\nif <file> already exists, ask for a confirmation to overwrite it"
    )]
    pub save: bool,

    #[arg(
        short = 'd',
        long,
        help = "Skip searching for the man page locally and directly download it from <https://manned.org> instead;\nthis option can be used when specifying a man page to open as an argument (`manora --download <man page>`);\nor in combination with the `-s / --save` option (`manora --download --save <man page>`)"
    )]
    pub download: bool,

    #[arg(
        value_name = "MAN_PAGE",
        help = "Man page to display, download, or save",
        required_if_eq_any([("save", "true"), ("download", "true")])
    )]
    pub man_page: Option<String>,

    #[arg(
        value_name = "FILE",
        help = "Optional destination PDF file to save the man page to with the `--save` option",
        requires = "save",
        value_hint = ValueHint::FilePath
    )]
    pub file: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

// Subcommands
#[derive(Subcommand)]
pub enum Commands {
    #[command(about = "Generate shell completion for the specified shell")]
    Completion {
        #[arg(value_enum)]
        shell: Shell,
    },

    #[command(about = "Generate the man page")]
    Manual,
}

// Print shell completions
pub fn print_completions<G: Generator>(generator: G, cmd: &mut Command) {
    generate(
        generator,
        cmd,
        cmd.get_name().to_string(),
        &mut io::stdout(),
    );
}

// Print man page with customized sections ordering and content
pub fn print_manual() -> anyhow::Result<()> {
    let man = Man::new(Args::command())
        .title("manora")
        .section("1")
        .date(r"\&") // Empty place holder for the date, it doesn't bring much value and may be a source of non-determinism
        .manual("Manora Manual");
    let mut roff = Roff::default();
    let mut stdout = io::stdout();

    // Title section
    man.render_title(&mut stdout)
        .context("Failed to render man page title")?;

    // Name section
    man.render_name_section(&mut stdout)
        .context("Failed to render man page name section")?;

    // Description section
    // By default (and according to the man page convention), this section is after the synopsis section
    //
    // But I personally think it makes more sense to have the synopsis section right before the
    // options section (as the synopsis section refers to the existing options)
    man.render_description_section(&mut stdout)
        .context("Failed to render man page description section")?;

    // Synopsis section
    man.render_synopsis_section(&mut stdout)
        .context("Failed to render man page synopsis section")?;

    // Options section
    man.render_options_section(&mut stdout)
        .context("Failed to render man page options section")?;

    // Subcommands section
    // Manually re-written because the default renderer references subcommands as separate man pages
    // (e.g. "cmd-subcommand(1)"), while those man pages do not exist for this project
    //
    // Iterate through each subcommand and reformat its name as "cmd subcommand" instead
    roff.control("SH", ["SUBCOMMANDS"]);
    for sub in Args::command()
        .get_subcommands()
        .filter(|sub| !sub.is_hide_set())
    {
        roff.control("TP", []);
        roff.text([bold(format!("manora {}", sub.get_name()))]);

        if let Some(about) = sub.get_about().or_else(|| sub.get_long_about()) {
            roff.text([roman(about.to_string())]);
        }
    }
    roff.control("TP", []); // The built-in help subcommand is hidden by default, so we manually write it
    roff.text([bold("manora help")]);
    roff.text([roman(
        "Print the general help message or the help of the given subcommand(s)",
    )]);
    roff.to_writer(&mut stdout)
        .context("Failed to render man page subcommands section")?;
    roff = Roff::default();

    // Exit status section
    // Manually written because it does not exist in the `clap_mangen` "Man" impl
    roff.control("SH", ["EXIT STATUS"]);
    for (code, description) in [
        ("0", "OK"),
        ("3", "No man page selected from the menu"),
        ("4", "Error when opening the man page as a PDF"),
        (
            "5",
            "Error when converting and exporting the man page as a PDF",
        ),
        ("6", "Error when creating the runtime directory"),
        (
            "7",
            "Error when downloading the man page from https://manned.org",
        ),
        ("8", "Error when asking confirmation to user"),
        ("99", "Failed to generate the man page"),
    ] {
        roff.control("TP", []);
        roff.text([bold(code)]);
        roff.text([roman(description)]);
    }
    roff.to_writer(&mut stdout)
        .context("Failed to render man page exit status section")?;
    roff = Roff::default();

    // See Also section
    // Manually written because it does not exist in the `clap_mangen` "Man" impl
    roff.control("SH", ["SEE ALSO"]);
    roff.text([roman("man(1), groff(1), xdg-mime(1), xdg-open(1)")]);
    roff.to_writer(&mut stdout)
        .context("Failed to render man page see also section")?;
    roff = Roff::default();

    // Bugs section
    // Manually written because it does not exist in the `clap_mangen` "Man" impl
    roff.control("SH", ["BUGS"]);
    roff.text([roman(
        "Please report bugs at <https://github.com/Antiz96/manora/issues>",
    )]);
    roff.to_writer(&mut stdout)
        .context("Failed to render man page bugs section")?;

    // Authors section
    man.render_authors_section(&mut stdout)
        .context("Failed to render man page authors section")?;

    Ok(())
}
