#[derive(Debug, Clone)]
pub struct Extension {
    pub name: String,
    pub description: String,
    pub required_packages: Vec<String>,
}

impl Extension {
    pub fn unavailable_reason(
        &self,
        packages: &crate::packages::PackageRegistry,
    ) -> Option<String> {
        self.required_packages.iter().find_map(|package_id| {
            if packages.is_enabled(package_id) {
                None
            } else if packages
                .entries()
                .iter()
                .any(|entry| entry.package.id() == package_id)
            {
                Some(format!("{package_id} package is disabled"))
            } else {
                Some(format!("Required package {package_id} is missing"))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Extension;
    use crate::packages::PackageRegistry;

    #[test]
    fn extensions_report_missing_and_disabled_package_requirements() {
        let mut packages = PackageRegistry::with_java();
        let extension = Extension {
            name: "Java tools".to_string(),
            description: "Requires Java support".to_string(),
            required_packages: vec!["java".to_string()],
        };
        assert_eq!(extension.unavailable_reason(&packages), None);

        packages.set_enabled("java", false);
        assert_eq!(
            extension.unavailable_reason(&packages).as_deref(),
            Some("java package is disabled")
        );

        let missing = Extension {
            required_packages: vec!["rust".to_string()],
            ..extension
        };
        assert_eq!(
            missing.unavailable_reason(&packages).as_deref(),
            Some("Required package rust is missing")
        );
    }
}
