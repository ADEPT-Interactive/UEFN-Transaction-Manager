use super::*;
use utm_desktop::utm::{json, Value};

fn entry(body: &gtk::Box, title: &str, value: &str) -> gtk::Entry {
    let input = gtk::Entry::new();
    input.set_text(value);
    field(body, title, &input);
    input
}
fn section(body: &gtk::Box, title: &str) {
    let heading = label(title);
    heading.add_css_class("heading");
    heading.set_margin_top(12);
    body.append(&heading);
}
fn toggle(body: &gtk::Box, title: &str, on: bool) -> gtk::CheckButton {
    let button = gtk::CheckButton::with_label(title);
    button.set_active(on);
    body.append(&button);
    button
}

pub(super) fn open(s: &Rc<Studio>, parent: &gtk::ApplicationWindow) {
    if !s.ready() {
        return;
    }
    let d = s.draft.borrow();
    let Some((r, _)) = d.selected() else {
        s.status.set_text("Select an offer first.");
        return;
    };
    let id = d.selection.clone();
    let rev = d.revision;
    let dialog = gtk::Dialog::builder()
        .title("Offer settings")
        .transient_for(parent)
        .modal(true)
        .default_width(540)
        .default_height(620)
        .destroy_with_parent(true)
        .build();
    dialog.add_button("Cancel", ResponseType::Cancel);
    dialog
        .add_button("Apply settings", ResponseType::Accept)
        .add_css_class("suggested-action");
    let body = gtk::Box::new(Vertical, 8);
    inset(&body);
    dialog.content_area().append(&scroll(&body));
    section(&body, edit::text(&r["name"]));
    let icon = entry(&body, "_Texture expression", edit::text(&r["iconTexture"]));
    let count = entry(
        &body,
        "Maximum _count",
        &r["maxCount"]
            .as_u64()
            .map(|v| v.to_string())
            .unwrap_or_default(),
    );
    count.set_sensitive(r["itemType"] == "consumable");
    let duration = entry(
        &body,
        "_Duration description",
        edit::text(&r["durationDescription"]),
    );
    let runtime = toggle(
        &body,
        "Set price at runtime",
        r["dynamicOffer"]["priceBehavior"] == "runtime",
    );
    section(&body, "Purchase restrictions");
    let entitlement = r.get("itemType").is_some();
    let rules = &r[if entitlement {
        "offerRestrictions"
    } else {
        "restrictions"
    }];
    let values = |key: &str| {
        edit::list(&rules[key])
            .map(edit::text)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let countries = entry(
        &body,
        "Blocked countries (US, CA)",
        &values("blockedCountryCodes"),
    );
    let platforms = entry(
        &body,
        "Blocked platforms (Xbox, iOS)",
        &values("blockedPlatformFamilies"),
    );
    let age = entry(
        &body,
        "Minimum _age",
        &rules["minimumPurchaseAge"]
            .as_u64()
            .map(|v| v.to_string())
            .unwrap_or_default(),
    );
    let flags = r["flags"].clone();
    let triggers = r["triggers"].clone();
    let mut controls = Vec::new();
    let mut bindings = Vec::new();
    let mut odds = None;
    let mut auto = None;
    if entitlement {
        section(&body, "Disclosures");
        for (key, name) in [
            ("paidArea", "Paid area"),
            ("consequentialToGameplay", "Affects gameplay"),
            ("paidRandomItem", "Paid random item"),
        ] {
            controls.push((key, toggle(&body, name, flags[key] == true)));
        }
        odds = Some(entry(
            &body,
            "_Odds disclosure",
            edit::text(&flags["paidRandomItemOdds"]),
        ));
        section(&body, "Device bindings");
        for (key, name) in [
            ("generateTriggerBinding", "Purchase trigger"),
            ("generateButtonBinding", "Purchase button"),
            ("generateSuccessTriggerBinding", "Success trigger"),
            (
                "generateOwnershipConfirmedTriggerBinding",
                "Ownership confirmed trigger",
            ),
        ] {
            if key == "generateOwnershipConfirmedTriggerBinding" && r["itemType"] != "durable" {
                continue;
            }
            bindings.push((key, toggle(&body, name, triggers[key] == true)));
        }
        if r["itemType"] == "consumable" {
            auto = Some(toggle(
                &body,
                "Automatically consume",
                r["autoConsume"] == true,
            ));
        }
    }
    let errors = label("");
    errors.set_wrap(true);
    errors.set_accessible_role(gtk::AccessibleRole::Status);
    errors.add_css_class("error");
    dialog.content_area().append(&errors);
    let state = s.clone();
    s.editing.set(true);
    let weak = Rc::downgrade(s);
    dialog.connect_hide(move |_| {
        if let Some(state) = weak.upgrade() {
            state.editing.set(false)
        }
    });
    dialog.connect_response(move |dialog, response| {
        if response != ResponseType::Accept {
            dialog.close();
            return;
        }
        let apply = || -> Result<()> {
            let mut draft = state.draft.borrow_mut();
            if draft.revision != rev || draft.selection != id {
                return Err("Reopen settings for the new revision.".into());
            }
            let mut values = draft.settings_fields(
                &icon.text(),
                &count.text(),
                &duration.text(),
                &countries.text(),
                &platforms.text(),
                &age.text(),
            )?;
            let record = draft.selected().ok_or("Select an offer")?.0;
            if runtime.is_active() != (record["dynamicOffer"]["priceBehavior"] == "runtime") {
                values["dynamicOffer"] = if runtime.is_active() {
                    json!({"priceBehavior":"runtime"})
                } else {
                    Value::Null
                };
            }
            if let Some(odds) = &odds {
                let mut f = flags.clone();
                let mut t = triggers.clone();
                if !f.is_object() {
                    return Err("Resolve malformed flags first.".into());
                }
                if t.is_null() {
                    t = json!({})
                }
                if !t.is_object() {
                    return Err("Resolve malformed bindings first.".into());
                }
                for (k, c) in &controls {
                    f[*k] = json!(c.is_active());
                }
                for (k, c) in &bindings {
                    if c.is_active() || t.get(*k).is_some() {
                        t[*k] = json!(c.is_active());
                    }
                }
                if odds.text().as_str() != edit::text(&f["paidRandomItemOdds"]) {
                    f["paidRandomItemOdds"] = json!(odds.text().as_str());
                }
                values["flags"] = f;
                if !t.as_object().unwrap().is_empty() {
                    values["triggers"] = t;
                }
                if let Some(c) = &auto {
                    values["autoConsume"] = json!(c.is_active());
                }
            }
            draft.apply_details(values)
        };
        match apply() {
            Ok(()) => {
                dialog.close();
                state.refresh();
                state.status.set_text("Offer settings updated.");
            }
            Err(e) => errors.set_text(&e.to_string()),
        }
    });
    dialog.present();
}

pub(super) fn groups(s: &Rc<Studio>, parent: &gtk::ApplicationWindow) {
    if !s.ready() {
        return;
    }
    let d = s.draft.borrow();
    let Some((r, _)) = d.selected() else {
        s.status.set_text("Select an offer first.");
        return;
    };
    let rev = d.revision;
    let id = d.selection.clone();
    let dialog = gtk::Dialog::builder()
        .title("Offer placement")
        .transient_for(parent)
        .modal(true)
        .default_width(520)
        .default_height(490)
        .destroy_with_parent(true)
        .build();
    dialog.add_button("Cancel", ResponseType::Cancel);
    let body = gtk::Box::new(Vertical, 8);
    inset(&body);
    dialog.content_area().append(&scroll(&body));
    section(&body, edit::text(&r["name"]));
    let info = label("Choose one change to apply to this draft. You can undo it in the catalog.");
    info.set_wrap(true);
    body.append(&info);
    let errors = label("");
    errors.set_wrap(true);
    errors.set_accessible_role(gtk::AccessibleRole::Status);
    dialog.content_area().append(&errors);
    for (heading, group) in [
        ("Storefronts", "focused"),
        ("Bundles", "bundles"),
        ("All Offers", "all"),
    ] {
        section(&body, heading);
        let choices = if group == "all" {
            vec![(
                if d.store_binding {
                    "Remove All Offers button binding"
                } else {
                    "Add All Offers button binding"
                }
                .to_string(),
                String::new(),
                "store",
            )]
        } else {
            match d.group_actions(group) {
                Ok(v) => v,
                Err(e) => {
                    s.status.set_text(&e.to_string());
                    return;
                }
            }
        };
        if choices.is_empty() {
            body.append(&label("Create a bundle with another offer first."));
        }
        for (name, key, action) in choices {
            let button = gtk::Button::with_label(&name);
            let state = s.clone();
            let selected = id.clone();
            let weak = dialog.downgrade();
            let message = errors.clone();
            button.connect_clicked(move |_| {
                let Some(dialog) = weak.upgrade() else { return };
                let result = {
                    let mut draft = state.draft.borrow_mut();
                    if draft.revision != rev || draft.selection != selected {
                        message.set_text("Reopen placement for the new revision.");
                        return;
                    }
                    if action == "store" {
                        draft.toggle_binding()
                    } else {
                        draft.group_change(group, &key, action)
                    }
                };
                match result {
                    Ok(()) => {
                        dialog.close();
                        state.refresh();
                        state
                            .status
                            .set_text("Placement updated. Use Undo to revert.");
                    }
                    Err(e) => message.set_text(&e.to_string()),
                }
            });
            body.append(&button);
        }
    }
    s.editing.set(true);
    let weak = Rc::downgrade(s);
    dialog.connect_hide(move |_| {
        if let Some(state) = weak.upgrade() {
            state.editing.set(false)
        }
    });
    dialog.connect_response(|d, _| d.close());
    dialog.present();
}
