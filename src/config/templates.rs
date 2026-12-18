use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::actions::build_prompt::action_instructions;
use crate::support::action::Action;
use crate::support::errors::AppError;
use crate::support::json_file::{read_json_or_default, write_json_atomic};

/// One prompt the Issue window can start Claude Code with. Built-ins carry the ids of the launch actions and can be
/// edited and reset but not deleted; the user's own templates can be added, renamed, edited and deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PromptTemplate {
    pub id: String,
    pub name: String,
    pub body: String,
    pub include_safety_check: bool,
    pub builtin: bool,
}

/// The contents of `templates.json`: the built-ins first, in the order of the launch actions, then the user's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Templates {
    pub templates: Vec<PromptTemplate>,
}

/// A template written without the switch keeps the safety check.
impl Default for PromptTemplate {
    fn default() -> PromptTemplate {
        PromptTemplate {
            id: String::new(),
            name: String::new(),
            body: String::new(),
            include_safety_check: true,
            builtin: false,
        }
    }
}

impl PromptTemplate {
    /// The built-in template of a launch action, with the text the app shipped with; `None` for Later and Ignore.
    pub fn builtin(action: Action) -> Option<PromptTemplate> {
        let template_id = action.template_id()?;
        let task = action_instructions(action)?;
        Some(PromptTemplate {
            id: template_id.to_string(),
            name: action.label().to_string(),
            body: format!(
                "{{details}}\n\nRead the issue with the Sentry tools (start from the permalink) before anything \
                 else.\n\n{{safety}}\n\nTask ({}):\n{task}",
                action.label(),
            ),
            include_safety_check: true,
            builtin: true,
        })
    }
}

impl Default for Templates {
    fn default() -> Templates {
        Templates {
            templates: builtin_templates(),
        }
    }
}

impl Templates {
    /// A missing file gives the built-ins; an invalid file is an error and is left as it is. A built-in missing from
    /// the file comes back with its default text, and templates with a blank or repeated id are dropped.
    pub fn load(config_dir: &Path) -> Result<Templates, AppError> {
        let stored: Templates = read_json_or_default(&config_dir.join("templates.json"))?;
        Ok(stored.with_builtins())
    }

    pub fn save(&self, config_dir: &Path) -> Result<(), AppError> {
        write_json_atomic(&config_dir.join("templates.json"), self)
    }

    pub fn find(&self, template_id: &str) -> Result<&PromptTemplate, AppError> {
        self.templates
            .iter()
            .find(|template| template.id == template_id)
            .ok_or_else(|| AppError::UnknownTemplate {
                template_id: template_id.to_string(),
            })
    }

    /// Adds a user template at the end of the list and returns its id.
    pub fn add(&mut self, name: &str) -> String {
        let template_id = self.next_user_id();
        self.templates.push(PromptTemplate {
            id: template_id.clone(),
            name: name.to_string(),
            body: "{link}\n\n".to_string(),
            include_safety_check: true,
            builtin: false,
        });
        template_id
    }

    /// Saves the edited name, body and safety switch of one template. The name and the body cannot be blank.
    pub fn update(
        &mut self,
        template_id: &str,
        name: &str,
        body: &str,
        include_safety_check: bool,
    ) -> Result<(), AppError> {
        if name.trim().is_empty() {
            return Err(invalid_template("Template name", "cannot be empty"));
        }
        if body.trim().is_empty() {
            return Err(invalid_template("Template text", "cannot be empty"));
        }
        let template = self.find_mut(template_id)?;
        template.name = name.trim().to_string();
        template.body = body.to_string();
        template.include_safety_check = include_safety_check;
        Ok(())
    }

    /// Puts a built-in back to the text, name and safety switch the app shipped with.
    pub fn reset(&mut self, template_id: &str) -> Result<(), AppError> {
        let Some(default_template) = builtin_templates()
            .into_iter()
            .find(|template| template.id == template_id)
        else {
            self.find(template_id)?;
            return Err(invalid_template(
                "Reset to default",
                "only built-in templates have a default",
            ));
        };
        *self.find_mut(template_id)? = default_template;
        Ok(())
    }

    pub fn delete(&mut self, template_id: &str) -> Result<(), AppError> {
        if self.find(template_id)?.builtin {
            return Err(invalid_template("Delete", "built-in templates cannot be deleted"));
        }
        self.templates.retain(|template| template.id != template_id);
        Ok(())
    }

    fn find_mut(&mut self, template_id: &str) -> Result<&mut PromptTemplate, AppError> {
        self.templates
            .iter_mut()
            .find(|template| template.id == template_id)
            .ok_or_else(|| AppError::UnknownTemplate {
                template_id: template_id.to_string(),
            })
    }

    /// `custom-1`, `custom-2`, ...: one more than the highest number in use, so a deleted id is never reused while a
    /// later one exists.
    fn next_user_id(&self) -> String {
        let highest_number = self
            .templates
            .iter()
            .filter_map(|template| template.id.strip_prefix("custom-"))
            .filter_map(|number| number.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        format!("custom-{}", highest_number + 1)
    }

    /// Built-ins first in action order (saved text when the file has it), then the user's templates in file order.
    fn with_builtins(self) -> Templates {
        let mut templates: Vec<PromptTemplate> = builtin_templates()
            .into_iter()
            .map(|default_template| {
                let saved_template = self
                    .templates
                    .iter()
                    .find(|template| template.id == default_template.id)
                    .cloned();
                match saved_template {
                    Some(saved_template) => PromptTemplate {
                        builtin: true,
                        ..saved_template
                    },
                    None => default_template,
                }
            })
            .collect();
        let mut seen_ids: HashSet<String> = templates.iter().map(|template| template.id.clone()).collect();
        for template in self.templates {
            if template.id.trim().is_empty() || seen_ids.contains(&template.id) {
                continue;
            }
            seen_ids.insert(template.id.clone());
            templates.push(PromptTemplate {
                builtin: false,
                ..template
            });
        }
        Templates { templates }
    }
}

fn builtin_templates() -> Vec<PromptTemplate> {
    Action::all().into_iter().filter_map(PromptTemplate::builtin).collect()
}

fn invalid_template(setting: &str, message: &str) -> AppError {
    AppError::InvalidSetting {
        setting: setting.to_string(),
        message: message.to_string(),
    }
}
