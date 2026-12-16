#[cfg(test)]
mod registry_compat_tests {
    use super::*;

    #[test]
    fn registrations_preserve_exact_names_without_alias_fallback() {
        let registry = LanguageRegistry {
            languages: Mutex::new(HashMap::new()),
        };
        registry.register(
            "json",
            &LanguageConfig {
                name: "canonical".into(),
            },
        );
        assert!(registry.language("jsonc").is_none());
        registry.register(
            "jsonc",
            &LanguageConfig {
                name: "custom alias".into(),
            },
        );
        registry.register(
            "JSON",
            &LanguageConfig {
                name: "custom uppercase".into(),
            },
        );
        assert_eq!(registry.language("json").unwrap().name, "canonical");
        assert_eq!(registry.language("jsonc").unwrap().name, "custom alias");
        assert_eq!(registry.language("JSON").unwrap().name, "custom uppercase");
        assert!(registry.language("Json").is_none());
        let mut names = registry.languages();
        names.sort();
        assert_eq!(names, vec!["JSON", "json", "jsonc"]);
        assert_eq!(registry.editing_language_name("jsonc"), "jsonc");
        assert_eq!(registry.editing_language_name("JSON"), "JSON");
        assert_eq!(registry.editing_language_name("pyi"), "python");
    }
}
