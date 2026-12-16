// SPDX-FileCopyrightText: 2026 JustPav
// SPDX-FileCopyrightText: 2026 SmoothTeam
//
// SPDX-License-Identifier: LGPL-3.0-or-later WITH LGPL-3.0-linking-exception

use std::borrow::Cow;
use std::collections::HashMap;
use std::fs::{read, read_dir};
use std::iter::once;
use std::path::PathBuf;
use std::slice::from_ref;

use i18n_embed::fluent::FluentLanguageLoader;
use i18n_embed::{I18nAssets, I18nEmbedError, LanguageLoader};

pub use unic_langid::LanguageIdentifier;
use unic_langid::langid;

use up_abi_kit::error::ErrorKind;

mod command;
mod error;

const FALLBACK_LANGUAGE: LanguageIdentifier = langid!("en");
const CARGO_LAND_FILE: &str = env!("CARGO_PKG_NAME");
const BUILDIN_LOCALIZATION_FILE: &str = concat!(env!("CARGO_PKG_NAME"), ".ftl");
const BUILDIN_LOCALIZATION_TEXT: &str = include_str!(concat!("../i18n/en/", env!("CARGO_PKG_NAME"), ".ftl"));

struct LocalizetionBuildin<'text>(&'text str);

impl I18nAssets for LocalizetionBuildin<'_> {
    fn get_files(&self, _file_path: &str) -> Vec<Cow<'_, [u8]>> {
        vec![
            Cow::Borrowed(self.0.as_bytes()),
            Cow::Borrowed(BUILDIN_LOCALIZATION_TEXT.as_bytes()),
        ]
    }

    fn filenames_iter(&self) -> Box<dyn Iterator<Item = String> + '_> {
        Box::new(once(format!("{FALLBACK_LANGUAGE}/{BUILDIN_LOCALIZATION_FILE}")))
    }
}

pub struct LocalizetionFolder {
    locale_folder: PathBuf,
}

impl LocalizetionFolder {
    pub fn new(locale_folder: impl Into<PathBuf>) -> LocalizetionFolder {
        LocalizetionFolder {
            locale_folder: locale_folder.into(),
        }
    }
}

impl I18nAssets for LocalizetionFolder {
    fn get_files(&self, file_path: &str) -> Vec<Cow<'_, [u8]>> {
        let file = self.locale_folder.join(file_path);

        let Some(language) = file.parent() else {
            return Vec::new();
        };

        match (read(&file), read(language.join(BUILDIN_LOCALIZATION_FILE))) {
            (Ok(own), Ok(shared)) => vec![Cow::Owned(own), Cow::Owned(shared)],
            _ => Vec::new(),
        }
    }

    fn filenames_iter(&self) -> Box<dyn Iterator<Item = String> + '_> {
        let mut files = Vec::new();

        let Ok(languages) = read_dir(&self.locale_folder) else {
            return Box::new(files.into_iter());
        };

        for language in languages.filter_map(Result::ok) {
            let path = language.path();

            if !path.join(BUILDIN_LOCALIZATION_FILE).is_file() {
                continue;
            }

            let Ok(entries) = read_dir(&path) else {
                continue;
            };

            let language = language.file_name();

            for file in entries.filter_map(Result::ok) {
                files.push(format!(
                    "{}/{}",
                    language.to_string_lossy(),
                    file.file_name().to_string_lossy()
                ));
            }
        }

        Box::new(files.into_iter())
    }
}

pub trait Localize {
    type Output;

    fn localize(self, loader: &Loader) -> Self::Output;
}

pub struct Loader {
    language: LanguageIdentifier,
    translations: FluentLanguageLoader,
}

impl Loader {
    pub fn build(fallback: &str) -> Result<Loader, ErrorKind> {
        let translations = FluentLanguageLoader::new(CARGO_LAND_FILE, FALLBACK_LANGUAGE);

        translations
            .load_languages(&LocalizetionBuildin(fallback), from_ref(&FALLBACK_LANGUAGE))
            .map_err(|_| ErrorKind::InvalidEntry)?;
        translations.set_use_isolating(false);

        Ok(Loader {
            language: FALLBACK_LANGUAGE,
            translations,
        })
    }

    pub fn file(folder: &LocalizetionFolder, file: &str, language: LanguageIdentifier) -> Result<Loader, ErrorKind> {
        let error = |error: I18nEmbedError| match error {
            I18nEmbedError::LanguageNotAvailable(..) => ErrorKind::NotFound,
            I18nEmbedError::ErrorParsingFileUtf8(..) => ErrorKind::InvalidEntry,
            _ => ErrorKind::Unexpected,
        };

        let translations = FluentLanguageLoader::new(file, FALLBACK_LANGUAGE);

        if !translations
            .available_languages(folder)
            .map_err(error)?
            .contains(&language)
        {
            return Err(ErrorKind::NotFound);
        }

        translations
            .load_languages(folder, from_ref(&language))
            .map_err(error)?;
        translations.set_use_isolating(false);

        Ok(Loader { language, translations })
    }

    pub fn language(&self) -> &LanguageIdentifier {
        &self.language
    }

    pub fn message(&self, key: &str, args: &[(&str, &str)]) -> String {
        if args.is_empty() {
            return self.translations.get(key);
        }

        self.translations
            .get_args(key, args.iter().copied().collect::<HashMap<_, _>>())
    }

    pub fn localize<Value: Localize>(&self, value: Value) -> Value::Output {
        value.localize(self)
    }
}
