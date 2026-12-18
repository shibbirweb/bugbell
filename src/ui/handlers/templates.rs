use slint::{ComponentHandle, ModelRc, SharedString, StandardListViewItem, VecModel};

use crate::actions::template_form::{placeholder_warning, preview_template, variable_rows};
use crate::config::templates::{PromptTemplate, Templates};
use crate::support::errors::AppError;
use crate::ui::handlers;
use crate::ui::{StatusTone, TemplateRow, TemplatesWindow, UiContext, VariableRow, with_context};

pub fn wire(context: &UiContext) {
    let window = &context.templates_window;
    let rows: Vec<VariableRow> = variable_rows()
        .into_iter()
        .map(|row| VariableRow {
            placeholder: row.placeholder.into(),
            meaning: row.meaning.into(),
            sample_value: row.sample_value.into(),
        })
        .collect();
    window.set_variables(ModelRc::new(VecModel::from(rows)));
    window.on_copy_variable(|row_index| with_context(|context| copy_variable(context, row_index)));
    window.on_template_selected(|template_index| with_context(|context| show_template(context, template_index)));
    window.on_form_edited(|| with_context(refresh_preview));
    window.on_add_template(|| with_context(add_template));
    window.on_save(|| with_context(save));
    window.on_reset_to_default(|| with_context(reset_to_default));
    window.on_delete_template(|| with_context(delete_template));
    window.on_close(|| {
        with_context(|context| {
            let _ = context.templates_window.hide();
        })
    });
}

/// Reads `templates.json` again, so edits made elsewhere show up. An invalid file is reported and nothing can be
/// changed, so it is never overwritten.
pub fn open(context: &UiContext) {
    let window = &context.templates_window;
    show_status(window, "", StatusTone::Neutral);
    match Templates::load(&context.paths.config_dir) {
        Ok(templates) => {
            window.set_can_edit(true);
            context.watcher.borrow_mut().update_templates(templates);
            handlers::issues::templates_changed(context);
        }
        Err(error) => {
            window.set_can_edit(false);
            show_status(window, &error.to_string(), StatusTone::Error);
        }
    }
    list_templates(context, None);
    if let Err(error) = window.show() {
        eprintln!("bugbell: cannot show the Templates window: {error}");
    }
}

/// Lists the templates and selects `keep_template_id` when it is still there, otherwise the first one.
fn list_templates(context: &UiContext, keep_template_id: Option<&str>) {
    let window = &context.templates_window;
    let templates = context.watcher.borrow().templates().clone();
    let rows: Vec<StandardListViewItem> = templates
        .templates
        .iter()
        .map(|template| StandardListViewItem::from(template_row_text(template).as_str()))
        .collect();
    let template_rows: Vec<TemplateRow> = templates
        .templates
        .iter()
        .map(|template| TemplateRow {
            name: template.name.as_str().into(),
            is_builtin: template.builtin,
        })
        .collect();
    let selected_position = keep_template_id
        .and_then(|template_id| {
            templates
                .templates
                .iter()
                .position(|template| template.id == template_id)
        })
        .unwrap_or(0);
    let selected_index = i32::try_from(selected_position).unwrap_or(0);
    window.set_templates(ModelRc::new(VecModel::from(rows)));
    window.set_template_rows(ModelRc::new(VecModel::from(template_rows)));
    window.set_selected_template(selected_index);
    show_template(context, selected_index);
}

/// Fills the form from the saved template and remembers its id, so Save, Reset and Delete act on the template the
/// form shows. Unsaved edits to the one shown before are dropped.
fn show_template(context: &UiContext, template_index: i32) {
    let window = &context.templates_window;
    let Some(template) = listed_template(context, template_index) else {
        window.set_shown_template_id(SharedString::new());
        window.set_has_selection(false);
        window.set_name_text(SharedString::new());
        window.set_body_text(SharedString::new());
        window.set_preview_text(SharedString::new());
        window.set_warning_text(SharedString::new());
        return;
    };
    window.set_shown_template_id(template.id.as_str().into());
    window.set_has_selection(true);
    window.set_is_builtin(template.builtin);
    window.set_name_text(template.name.into());
    window.set_body_text(template.body.into());
    window.set_include_safety_check(template.include_safety_check);
    refresh_preview(context);
}

fn refresh_preview(context: &UiContext) {
    let window = &context.templates_window;
    let body = window.get_body_text();
    window.set_preview_text(preview_template(&body, window.get_include_safety_check()).into());
    window.set_warning_text(placeholder_warning(&body).into());
}

fn add_template(context: &UiContext) {
    change_templates(context, "Template added: write its text, then Save.", |templates| {
        Ok(templates.add("New template"))
    });
}

fn save(context: &UiContext) {
    let window = &context.templates_window;
    let Some(template) = shown_template(context) else {
        show_status(window, "Pick a template in the list first.", StatusTone::Warning);
        return;
    };
    let name = window.get_name_text().to_string();
    let body = window.get_body_text().to_string();
    let include_safety_check = window.get_include_safety_check();
    change_templates(context, "Template saved.", |templates| {
        templates.update(&template.id, &name, &body, include_safety_check)?;
        Ok(template.id.clone())
    });
}

fn reset_to_default(context: &UiContext) {
    let window = &context.templates_window;
    let Some(template) = shown_template(context) else {
        show_status(window, "Pick a template in the list first.", StatusTone::Warning);
        return;
    };
    change_templates(context, "Template reset to its default text.", |templates| {
        templates.reset(&template.id)?;
        Ok(template.id.clone())
    });
}

fn delete_template(context: &UiContext) {
    let window = &context.templates_window;
    let Some(template) = shown_template(context) else {
        show_status(window, "Pick a template in the list first.", StatusTone::Warning);
        return;
    };
    change_templates(context, "Template deleted.", |templates| {
        templates.delete(&template.id)?;
        Ok(String::new())
    });
}

/// Loads `templates.json`, applies `change`, saves it and hands the result to the Watcher and the Issue window.
/// `change` returns the id of the template to select afterwards. On any error nothing is saved.
fn change_templates(
    context: &UiContext,
    done_text: &str,
    change: impl FnOnce(&mut Templates) -> Result<String, AppError>,
) {
    let window = &context.templates_window;
    let changed = Templates::load(&context.paths.config_dir).and_then(|mut templates| {
        let selected_template_id = change(&mut templates)?;
        templates.save(&context.paths.config_dir)?;
        Ok((templates, selected_template_id))
    });
    match changed {
        Ok((templates, selected_template_id)) => {
            context.watcher.borrow_mut().update_templates(templates);
            list_templates(context, Some(selected_template_id.as_str()));
            handlers::issues::templates_changed(context);
            show_status(window, done_text, StatusTone::Success);
        }
        Err(error) => show_status(window, &error.to_string(), StatusTone::Error),
    }
}

/// Puts one placeholder on the clipboard, ready to paste into the prompt text.
fn copy_variable(context: &UiContext, row_index: i32) {
    let window = &context.templates_window;
    let Some(row) = usize::try_from(row_index)
        .ok()
        .and_then(|row_position| variable_rows().into_iter().nth(row_position))
    else {
        return;
    };
    let copied = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(row.placeholder.clone()));
    match copied {
        Ok(()) => show_status(window, &format!("Copied {}", row.placeholder), StatusTone::Success),
        Err(error) => show_status(
            window,
            &format!("Cannot copy {}: {error}", row.placeholder),
            StatusTone::Error,
        ),
    }
}

fn show_status(window: &TemplatesWindow, message: &str, tone: StatusTone) {
    window.set_status_text(message.into());
    window.set_status_tone(tone);
}

/// The template whose text the form shows, found by id, whatever row the list has selected.
fn shown_template(context: &UiContext) -> Option<PromptTemplate> {
    let shown_template_id = context.templates_window.get_shown_template_id();
    context
        .watcher
        .borrow()
        .templates()
        .find(&shown_template_id)
        .ok()
        .cloned()
}

fn listed_template(context: &UiContext, template_index: i32) -> Option<PromptTemplate> {
    let template_position = usize::try_from(template_index).ok()?;
    context
        .watcher
        .borrow()
        .templates()
        .templates
        .get(template_position)
        .cloned()
}

fn template_row_text(template: &PromptTemplate) -> String {
    if template.builtin {
        return format!("{} (built in)", template.name);
    }
    template.name.clone()
}
