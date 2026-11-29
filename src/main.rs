//! Manora - A simple CLI & TUI tool to display, download and save man pages as PDF files

use clap::{CommandFactory, Parser};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process;

mod args;
mod convert;
mod download;
mod menu;
mod open;
mod rundir;

fn main() {
    // Parse arguments
    let args = args::Args::parse();
    let no_args = args.man_page.is_none() && args.file.is_none();

    // Generate shell completions if the `completion` subcommand is passed
    if let Some(args::Commands::Completion { shell }) = args.command {
        args::print_completions(shell, &mut args::Args::command());
        return;
    }

    // Generate the man page if the `manual` subcommand is passed
    if let Some(args::Commands::Manual) = args.command {
        args::print_manual().unwrap_or_else(|error| {
            eprintln!("Error: {error:?}");
            process::exit(99);
        });
        return;
    }

    // Define empty (optional) and mutable man_page variable
    // Will be set either from the menu or the first positional CLI argument
    // Used later to track the selected man page
    let mut man_page: Option<String> = None;

    // Initialize menu_download_mode variable
    // Used later to track if the man page has been selected from the "download" mode
    // in the TUI menu
    let mut menu_download_mode = false;

    // Define empty (optional) and mutable dl_man_page variable
    // Will eventually be populated via the "download" feature (containing the raw downloaded man page)
    // Used later to skip local conversion and convert the downloaded content instead
    let mut dl_man_page: Option<String> = None;

    // Define empty (optional) and mutable dest_file_path variable
    // Will eventually be set from the save feature or fallback to the runtime dir
    // Used later to determine where the man page should be saved on the filesystem
    let mut dest_file_path: Option<PathBuf> = None;

    // Show TUI menu to choose man page if the -m / --menu arg (or no arg) is passed
    if args.menu || no_args {
        let (selected_man_page, download_mode) = menu::show_menu().unwrap_or_else(|error| {
            eprintln!("Error: {error:?}");
            process::exit(3);
        });

        // Return man page & download mode status (boolean) for later operations
        man_page = Some(selected_man_page);
        menu_download_mode = download_mode;
    }

    // Download man page from https://manned.org if the -d / --download arg is passed
    // or if the man page selection was made from the "download" mode in the TUI menu
    if args.download || menu_download_mode {
        // Set man page, inherited from the menu (download mode) or positional argument
        let selected_man_page = man_page.unwrap_or_else(|| {
            // Just making the assumption visible
            // In theory, we should never reach that expect() at that point
            args.man_page.clone().expect("Error: Man page not set\nThe man page should have been selected from the menu or provided as an argument")
        });

        // Download man page from https://manned.org
        let selected_dl_man_page =
            download::download_man_page(&selected_man_page).unwrap_or_else(|error| {
                eprintln!("Error: {error:?}");
                process::exit(7);
            });

        // Return the selected man page & downloaded man page for later operations
        man_page = Some(selected_man_page);
        dl_man_page = Some(selected_dl_man_page);
    }

    // Save the man page as a PDF file if the -s / --save arg is passed
    if args.save {
        // Set man page, inherited from previous definition or positional argument
        let selected_man_page = man_page.unwrap_or_else(|| {
            // Just making the assumption visible
            // In theory, we should never reach that expect() at that point
            args.man_page.clone().expect("Error: Man page not set\nThe man page should have been selected from the menu or provided as an argument")
        });

        // Set destination file from positional argument or fallback to default filename
        let dest_file = args
            .file
            .unwrap_or_else(|| format!("man_{selected_man_page}.pdf").into());

        // Convert from string to Path
        let file_path = Path::new(&dest_file);

        // Ask confirmation to overwrite the destination file if it already exists
        if file_path.exists() {
            print!(
                "The {} file already exists\nOverwrite? [y/N] ",
                dest_file.display()
            );
            io::stdout().flush().unwrap_or_else(|error| {
                eprintln!("Error: Can't flush stdout\n{error}");
                process::exit(8);
            });

            let mut answer = String::new();
            io::stdin().read_line(&mut answer).unwrap_or_else(|error| {
                eprintln!("Error: Can't read stdin\n{error}");
                process::exit(8);
            });

            if matches!(answer.trim().to_lowercase().as_str(), "y" | "yes") {
                println!();
            } else {
                process::exit(8);
            }
        }

        // Return the man page & destination file path for later operations
        man_page = Some(selected_man_page);
        dest_file_path = Some(file_path.to_path_buf());
    }

    // Set man page, inherited from previous definition or positional argument
    let man_page = man_page
        .or_else(|| args.man_page.clone())
        // Just making the assumption visible
        // In theory, we should never reach that expect() at that point
        .expect("Error: Man page not set\nThe man page should have been selected from the menu or provided as an argument");

    // Set destination file path, inherited from previous definition (if we come from the -s /
    // --save arg) or set in runtime dir otherwise.
    let dest_file_path = dest_file_path.unwrap_or_else(|| {
        // Create runtime directory (if it doesn't exist)
        // Needed to store the man page before opening it
        let run_dir = rundir::create_run_dir().unwrap_or_else(|error| {
            eprintln!("Error: {error:?}");
            process::exit(6);
        });

        // Set the destination path to the runtime dir
        run_dir.join(format!("{man_page}.pdf"))
    });

    // If we don't come from the download menu more or the -d / --download arg, search for the man page
    // locally
    if dl_man_page.is_none() {
        // Convert local man page as a PDF file and save it to the destination file
        convert::convert_man_page(&man_page, &dest_file_path).unwrap_or_else(|error| {
            // If the man page isn't found locally, offer to download it from https://manned.org
            if error
                .downcast_ref::<io::Error>()
                .is_some_and(|error| error.kind() == ErrorKind::NotFound)
            {
                eprintln!("Error: {error}");
                print!("Would you like to try downloading it from https://manned.org? [Y/n] ");
                io::stdout().flush().unwrap_or_else(|error| {
                    eprintln!("Error: Can't flush stdout\n{error}");
                    process::exit(8);
                });

                let mut answer = String::new();
                io::stdin().read_line(&mut answer).unwrap_or_else(|error| {
                    eprintln!("Error: Can't read stdin\n{error}");
                    process::exit(8);
                });

                if matches!(answer.trim().to_lowercase().as_str(), "" | "y" | "yes") {
                    println!();
                    // Download man page
                    let selected_dl_man_page = download::download_man_page(&man_page)
                        .unwrap_or_else(|error| {
                            eprintln!("Error: {error:?}");
                            process::exit(7);
                        });

                    // Return downloaded man page for later operations
                    dl_man_page = Some(selected_dl_man_page);
                } else {
                    process::exit(8);
                }
            // For any other kind of error, return it and exit
            } else {
                eprintln!("Error: {error:?}");
                process::exit(5);
            }
        });
    }

    // If we come from the download menu mode, the -d / --download arg or if the man page was downloaded
    // after it wasn't found locally, use the downloaded man page instead
    if let Some(dl_man_page) = dl_man_page {
        // Convert downloaded man page as a PDF file and save it to the destination file
        convert::convert_downloaded_man_page(&dl_man_page, &dest_file_path).unwrap_or_else(
            |error| {
                eprintln!("Error: {error:?}");
                process::exit(5);
            },
        );
    };

    // If we come from the save arg, print info message
    if args.save {
        println!(
            "The {man_page} man page has been saved to the {} file",
            dest_file_path.display()
        );
    // Otherwise, open the man page in PDF reader
    } else {
        open::open_pdf_man_page(&dest_file_path).unwrap_or_else(|error| {
            eprintln!("Error: {error:?}");
            process::exit(4);
        });
    }
}
