//! Makes one function per text of the app out of the Fluent files in i18n/ (docs/MANIFEST-TECHNIK.md §4), so that a text that does not
//! exist or gets the wrong arguments does not compile. The result lies in the build directory: nobody edits it and it never conflicts.
use fluent_typed::{build_from_locales_folder, BuildOptions, FtlOutputOptions, LintLevel};

fn main() -> std::process::ExitCode {
    let out = std::env::var("OUT_DIR").unwrap_or_default();
    build_from_locales_folder(
        BuildOptions::default()
            .with_locales_folder("i18n")
            .with_default_language("de")
            .with_prefix("")
            .with_lint_level(LintLevel::Strict)
            .with_output_file_path(&format!("{out}/texts.rs"))
            .with_ftl_output(FtlOutputOptions::single_file(&format!("{out}/texts.ftl")))
            .without_format()
            // German and English only run left to right; the marks would stand in the way of every comparison of a name
            .without_bidi_isolation(),
    )
}
