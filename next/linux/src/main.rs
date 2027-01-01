#![forbid(unsafe_code)]
mod details;
mod diagnostics;
use gtk::{
    glib,
    prelude::*,
    Orientation::{Horizontal, Vertical},
    ResponseType,
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};
use utm_desktop::{
    model::Draft,
    utm::{catalog::Result, edit},
};

struct Studio {
    descriptor: RefCell<Option<PathBuf>>,
    draft: RefCell<Draft>,
    agent: RefCell<Option<utm_desktop::agent::Agent>>,
    endpoint: gtk::Label,
    recovery: RefCell<Option<std::path::PathBuf>>,
    ids: RefCell<Vec<String>>,
    updating: Cell<bool>,
    editing: Cell<bool>,
    title: gtk::Label,
    status: gtk::Label,
    search: gtk::SearchEntry,
    count: gtk::Label,
    membership: gtk::Button,
    remove: gtk::Button,
    list: gtk::ListBox,
    key: gtk::Label,
    name: gtk::Entry,
    price: gtk::Entry,
    short: gtk::Entry,
    description: gtk::TextView,
    chooser: RefCell<Option<gtk::FileChooserNative>>,
}

fn label(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.);
    l
}
fn scroll(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .child(child)
        .build()
}
fn field(container: &gtk::Box, title: &str, widget: &impl IsA<gtk::Widget>) {
    let l = label(title);
    l.set_use_underline(true);
    l.set_mnemonic_widget(Some(widget));
    container.append(&l);
    container.append(widget);
}
fn inset(b: &gtk::Box) {
    b.set_margin_start(20);
    b.set_margin_end(20);
    b.set_margin_top(18);
    b.set_margin_bottom(18);
}
fn review(parent: &gtk::ApplicationWindow, title: &str, text: &str, code: bool) {
    let view = gtk::TextView::builder()
        .editable(false)
        .accepts_tab(false)
        .monospace(code)
        .left_margin(14)
        .top_margin(14)
        .build();
    if !code {
        view.set_wrap_mode(gtk::WrapMode::WordChar);
    }
    view.buffer().set_text(text);
    let dialog = gtk::Window::builder()
        .transient_for(parent)
        .destroy_with_parent(true)
        .modal(true)
        .title(title)
        .default_width(820)
        .default_height(540)
        .child(&scroll(&view))
        .build();
    dialog.present()
}

fn wine_paths(parent: &gtk::ApplicationWindow, state: Rc<Studio>) {
    let body = gtk::Box::new(Vertical, 10);
    inset(&body);
    let info = label("Wine support is experimental. Compare paths offline or check a running editor. Only Compile sends a Workflow request. Save the draft separately first.");
    info.set_wrap(true);
    body.append(&info);
    let prefix = gtk::Entry::new();
    let local = gtk::Entry::new();
    let reported = gtk::Entry::new();
    prefix.set_placeholder_text(Some("/home/user/.wine"));
    local.set_placeholder_text(Some("/home/user/.wine/drive_c/Island/Content"));
    reported.set_placeholder_text(Some(r"C:\Island\Content"));
    field(&body, "Wine _prefix", &prefix);
    field(&body, "_Linux Content directory", &local);
    field(&body, "_Windows path reported by the editor", &reported);
    let check = gtk::Button::with_mnemonic("_Compare paths");
    body.append(&check);
    let output = label("");
    output.set_wrap(true);
    output.set_selectable(true);
    output.set_accessible_role(gtk::AccessibleRole::Status);
    body.append(&output);
    let pid = gtk::Entry::new();
    pid.set_input_purpose(gtk::InputPurpose::Digits);
    let log = gtk::Entry::new();
    log.set_placeholder_text(Some("…/Saved/Logs/UnrealEditorFortnite.log"));
    let status = gtk::Button::with_mnemonic("Check _editor");
    let compile = gtk::Button::with_mnemonic("_Compile saved Verse");
    let actions = gtk::Box::new(Horizontal, 8);
    actions.append(&status);
    actions.append(&compile);
    let group = gtk::Box::new(Vertical, 8);
    field(&group, "Editor _PID", &pid);
    field(&group, "Current editor _log", &log);
    group.append(&actions);
    let section = gtk::Expander::builder()
        .label("Live Workflow  ·  Requires an open project descriptor")
        .child(&group)
        .build();
    body.append(&section);
    let window = gtk::Window::builder()
        .transient_for(parent)
        .destroy_with_parent(true)
        .modal(true)
        .title("Wine editor")
        .default_width(560)
        .child(&scroll(&body))
        .default_height(560)
        .build();
    if let Some(path) = state
        .draft
        .borrow()
        .managed_path()
        .and_then(std::path::Path::parent)
    {
        local.set_text(&path.to_string_lossy());
    }
    let verified = Rc::new(RefCell::new(None));
    compile.set_sensitive(false);
    for entry in [&prefix, &local, &reported, &pid, &log] {
        let approved = verified.clone();
        let run = compile.downgrade();
        entry.connect_changed(move |_| {
            approved.borrow_mut().take();
            if let Some(run) = run.upgrade() {
                run.set_sensitive(false);
            }
        });
        let result = output.clone();
        entry.connect_changed(move |_| result.set_text(""));
    }
    let busy = Rc::new(Cell::new(false));
    window.connect_close_request({
        let busy = busy.clone();
        move |_| {
            if busy.get() {
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        }
    });
    for (btn, build) in [(&status, false), (&compile, true)] {
        let (prefix, local, reported, pid, log) = (
            prefix.clone(),
            local.clone(),
            reported.clone(),
            pid.clone(),
            log.clone(),
        );
        let (state, approved, run, busy, body, out) = (
            state.clone(),
            verified.clone(),
            compile.downgrade(),
            busy.clone(),
            body.downgrade(),
            output.clone(),
        );
        let window = window.downgrade();
        btn.connect_clicked(move |_| {
            let (Some(body), Some(run)) = (body.upgrade(), run.upgrade()) else {
                return;
            };
            let inputs = || -> Result<_> {
                if busy.get() || !state.ready() {
                    return Err("Finish any pending edits or editor work first.".into());
                }
                diagnostics::check_paths(&prefix.text(), &local.text(), &reported.text())?;
                let project = state
                    .descriptor
                    .borrow()
                    .clone()
                    .ok_or("Open the project descriptor first.")?;
                let d = state.draft.borrow();
                let content = d
                    .managed_path()
                    .and_then(std::path::Path::parent)
                    .ok_or("Select a managed project.")?;
                if !d.bound_to(&project)?
                    || content.canonicalize()?
                        != PathBuf::from(local.text().as_str()).canonicalize()?
                    || !d.source_current()?
                {
                    return Err(
                        "Project or saved source changed. Reopen it before connecting.".into(),
                    );
                }
                if build
                    && (d.unsynced() || d.first_source() || *approved.borrow() != Some(d.revision))
                {
                    return Err("Sync first, then check the editor again.".into());
                }
                Ok((
                    project.canonicalize()?,
                    PathBuf::from(prefix.text().as_str()),
                    pid.text().parse::<u32>()?,
                    PathBuf::from(log.text().as_str()),
                    d.revision,
                ))
            };
            let (project, prefix, pid, log, rev) = match inputs() {
                Ok(v) => v,
                Err(e) => {
                    out.set_text(&e.to_string());
                    return;
                }
            };
            approved.borrow_mut().take();
            run.set_sensitive(false);
            busy.set(true);
            state.editing.set(true);
            body.set_sensitive(false);
            out.set_text(if build {
                "Compiling saved Verse…"
            } else {
                "Checking editor identity and socket ownership…"
            });
            let handle = std::thread::spawn(move || {
                diagnostics::workflow(&project, &prefix, pid, &log, build)
            });
            let (state, approved, run, busy, body, out, window) = (
                state.clone(),
                approved.clone(),
                run.clone(),
                busy.clone(),
                body.clone(),
                out.clone(),
                window.clone(),
            );
            let mut job = Some(handle);
            glib::timeout_add_local(std::time::Duration::from_millis(120), move || {
                if !job.as_ref().unwrap().is_finished() {
                    return glib::ControlFlow::Continue;
                }
                busy.set(false);
                state.editing.set(false);
                body.set_sensitive(true);
                let result = job
                    .take()
                    .unwrap()
                    .join()
                    .unwrap_or_else(|_| Err("Workflow check interrupted".to_owned()));
                match result {
                    Ok(message) if !build => {
                        *approved.borrow_mut() = Some(rev);
                        run.set_sensitive(true);
                        out.set_text(&message);
                    }
                    Ok(message) => {
                        out.set_text(
                            "Build response received. Check the editor again before rebuilding.",
                        );
                        if let Some(parent) = window.upgrade() {
                            let dialog = gtk::MessageDialog::builder()
                                .transient_for(&parent)
                                .modal(true)
                                .text("Verse build")
                                .secondary_text(message)
                                .buttons(gtk::ButtonsType::Close)
                                .build();
                            dialog.connect_response(|dlg, _| dlg.close());
                            dialog.present()
                        }
                    }
                    Err(err) => out.set_text(&err),
                }
                glib::ControlFlow::Break
            });
        });
    }
    check.connect_clicked(move |_| {
        match diagnostics::check_paths(&prefix.text(), &local.text(), &reported.text()) {
            Ok(message) => output.set_text(message),
            Err(err) => output.set_text(&err.to_string()),
        }
    });
    window.present();
}
impl Studio {
    fn description(&self) -> glib::GString {
        let b = self.description.buffer();
        b.text(&b.start_iter(), &b.end_iter(), true)
    }
    fn pending(&self) -> bool {
        self.draft.borrow().selected().is_some_and(|(r, _)| {
            self.name.text().as_str() != edit::text(&r["name"])
                || self.short.text().as_str() != edit::text(&r["shortDescription"])
                || self.price.text().as_str() != r["priceVBucks"].to_string()
                || self.description().as_str() != edit::text(&r["description"])
        })
    }
    fn ready(&self) -> bool {
        if self.pending() {
            self.status
                .set_text("Apply your edits or choose Undo first.");
            false
        } else {
            true
        }
    }
    fn show(&self) {
        let d = self.draft.borrow();
        let current = d.selected();
        self.title.set_text(&format!(
            "{}{}",
            d.label,
            if d.dirty { "  ·  Unsaved draft" } else { "" }
        ));
        for w in [&self.price, &self.short, &self.name] {
            w.set_sensitive(current.is_some())
        }
        self.description.set_sensitive(current.is_some());
        self.membership.set_sensitive(current.is_some());
        self.remove.set_sensitive(current.is_some());
        let listed = d.reference().is_ok_and(|item| {
            edit::list(&d.data["storefrontMembership"]["allOffers"]).any(|entry| entry == &item)
        });
        self.membership.set_label(if listed {
            "Hide from a_ll offers"
        } else {
            "List in a_ll offers"
        });
        if let Some((r, _)) = current {
            self.key.set_text(&format!(
                "Verse key    {}    ·    ID    {}",
                edit::text(&r["verseKey"]),
                edit::text(&r["id"])
            ));
            self.name.set_text(edit::text(&r["name"]));
            self.short.set_text(edit::text(&r["shortDescription"]));
            self.price.set_text(&r["priceVBucks"].to_string());
            self.description
                .buffer()
                .set_text(edit::text(&r["description"]));
        } else {
            self.key.set_text("No matching offers");
            self.name.set_text("");
            self.short.set_text("");
            self.price.set_text("");
            self.description.buffer().set_text("");
        }
    }
    fn refresh(&self) {
        self.updating.set(true);
        while let Some(child) = self.list.first_child() {
            self.list.remove(&child)
        }
        let mut ids = vec![];
        for (id, row) in self.draft.borrow().rows(&self.search.text()) {
            let item = gtk::Box::new(Vertical, 4);
            item.set_margin_top(9);
            item.set_margin_bottom(9);
            item.set_margin_start(12);
            item.set_margin_end(12);
            let mut fields = row.split('\t');
            let title = label(fields.next().unwrap_or_default());
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let subtitle = label(&fields.collect::<Vec<_>>().join("   ·   "));
            subtitle.set_ellipsize(gtk::pango::EllipsizeMode::End);
            subtitle.add_css_class("dim-label");
            item.append(&title);
            item.append(&subtitle);
            self.list.append(&item);
            ids.push(id);
        }
        let index = ids
            .iter()
            .position(|id| *id == self.draft.borrow().selection)
            .unwrap_or(0);
        self.draft.borrow_mut().selection = ids.get(index).cloned().unwrap_or_default();
        self.count.set_text(&format!(
            "{} of {} offers",
            ids.len(),
            edit::rows(&self.draft.borrow().data).len()
        ));
        *self.ids.borrow_mut() = ids;
        self.list
            .select_row(self.list.row_at_index(index as i32).as_ref());
        self.show();
        self.search.set_sensitive(true);
        self.updating.set(false);
    }
    fn mutate(&self, operation: impl FnOnce(&mut Draft) -> Result<()>, reveal: bool) {
        if !self.ready() {
            return;
        }
        let result = operation(&mut self.draft.borrow_mut());
        match result {
            Ok(()) => {
                if reveal {
                    self.search.set_text("");
                }
                self.refresh();
                self.status
                    .set_text("Draft updated. Export a new JSON file to keep changes.");
                if reveal {
                    self.name.grab_focus();
                }
            }
            Err(err) => self.status.set_text(&err.to_string()),
        }
    }
    fn change(&self, undo: bool) -> Result<()> {
        if undo {
            if self.pending() {
                self.refresh();
                self.status.set_text("Unapplied edits discarded.");
                return Ok(());
            }
            if !self.draft.borrow_mut().revert()? {
                self.status.set_text("No earlier edits to undo.");
                return Ok(());
            }
        } else {
            self.draft.borrow_mut().apply(
                &self.name.text(),
                &self.price.text(),
                &self.short.text(),
                &self.description(),
            )?;
        }
        self.refresh();
        self.status
            .set_text("Draft ready. Export a new JSON file to keep changes.");
        Ok(())
    }
    fn choose(self: &Rc<Self>, win: &gtk::ApplicationWindow, save: bool) {
        if !self.ready() {
            return;
        }
        if !save && self.agent.borrow().is_some() {
            self.status
                .set_text("Close this project window before switching agent projects.");
            return;
        }
        if !save && self.draft.borrow().dirty {
            self.status
                .set_text("Export this draft before opening a different catalog.");
            return;
        }
        let action = if save {
            gtk::FileChooserAction::Save
        } else {
            gtk::FileChooserAction::Open
        };
        let dialog = gtk::FileChooserNative::new(
            Some(if save {
                "Export new JSON"
            } else {
                "Open project, catalog or managed Verse"
            }),
            Some(win),
            action,
            None,
            None,
        );
        dialog.set_modal(true);
        if save {
            dialog.set_current_name("catalog.json")
        }
        let weak = Rc::downgrade(self);
        dialog.connect_response(move |dlg, response| {
            let Some(s) = weak.upgrade() else { return };
            s.chooser.borrow_mut().take();
            if response != ResponseType::Accept {
                return;
            }
            let Some(path) = dlg.file().and_then(|f| f.path()) else {
                s.status
                    .set_text("Select a local file accessible to this application.");
                return;
            };
            let outcome = if save {
                let result = s.draft.borrow().export(&path);
                if result.is_ok() {
                    let unsynced = s.draft.borrow().unsynced();
                    s.draft.borrow_mut().dirty = unsynced;
                }
                result
            } else {
                Draft::open(&path).map(|d| {
                    *s.descriptor.borrow_mut() = Some(path);
                    *s.draft.borrow_mut() = d;
                    s.recovery.borrow_mut().take();
                    s.search.set_text("");
                })
            };
            match outcome {
                Ok(()) => {
                    s.refresh();
                    s.status.set_text(if save {
                        "Exported a new file."
                    } else {
                        "Catalog opened offline."
                    })
                }
                Err(e) => s.status.set_text(&e.to_string()),
            }
        });
        *self.chooser.borrow_mut() = Some(dialog.clone());
        dialog.show();
    }
}

fn build(app: &gtk::Application) {
    let win = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Transaction Manager")
        .default_width(1020)
        .default_height(680)
        .build();
    let s = Rc::new(Studio {
        chooser: RefCell::default(),
        agent: RefCell::default(),
        endpoint: label("Local catalog   ·   Agent access off"),
        recovery: RefCell::default(),
        descriptor: RefCell::new(None),
        draft: RefCell::new(Draft::sample()),
        ids: RefCell::default(),
        updating: Cell::new(false),
        editing: Cell::new(false),
        title: label(""),
        status: label("Offline sample   ·   Open a catalog to edit a copy."),
        search: gtk::SearchEntry::new(),
        count: label(""),
        membership: gtk::Button::with_mnemonic("List in a_ll offers"),
        remove: gtk::Button::with_mnemonic("Re_move"),
        list: gtk::ListBox::new(),
        name: gtk::Entry::new(),
        price: gtk::Entry::new(),
        short: gtk::Entry::new(),
        description: gtk::TextView::new(),
        key: label(""),
    });
    let header = gtk::HeaderBar::new();
    let open = gtk::Button::with_mnemonic("_Open");
    let export = gtk::Button::with_mnemonic("_Export");
    let wine = gtk::Button::with_mnemonic("_Wine editor");
    let weak = Rc::downgrade(&s);
    let parent = win.downgrade();
    wine.connect_clicked(move |_| {
        if let (Some(parent), Some(state)) = (parent.upgrade(), weak.upgrade()) {
            wine_paths(&parent, state);
        }
    });
    header.pack_start(&open);
    header.pack_start(&wine);
    header.pack_end(&export);
    s.title.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    header.set_title_widget(Some(&s.title));
    win.set_titlebar(Some(&header));
    let outer = gtk::Box::new(Vertical, 0);
    let split = gtk::Paned::new(Horizontal);
    split.set_position(340);
    split.set_vexpand(true);
    let side = gtk::Box::new(Vertical, 12);
    inset(&side);
    s.search
        .set_placeholder_text(Some("Search name or Verse key"));
    field(&side, "_Find offers", &s.search);
    s.count.set_accessible_role(gtk::AccessibleRole::Status);
    side.append(&s.count);
    s.list
        .update_property(&[gtk::accessible::Property::Label("Catalog offers")]);
    s.list.set_selection_mode(gtk::SelectionMode::Browse);
    side.append(&scroll(&s.list));
    let create = gtk::Box::new(Horizontal, 6);
    let kind = gtk::DropDown::from_strings(&["Durable", "Consumable", "Alternate", "Bundle"]);
    kind.update_property(&[gtk::accessible::Property::Label("New offer type")]);
    kind.set_hexpand(true);
    let add = gtk::Button::with_mnemonic("_Create");
    create.append(&kind);
    create.append(&add);
    side.append(&create);
    let state = s.clone();
    add.connect_clicked(move |_| {
        if let Some(&kind) =
            ["durable", "consumable", "alternate", "bundle"].get(kind.selected() as usize)
        {
            state.mutate(|d| d.add(kind), true);
        }
    });
    split.set_start_child(Some(&side));
    let editor = gtk::Box::new(Vertical, 12);
    inset(&editor);
    s.key.add_css_class("dim-label");
    s.key.set_selectable(true);
    s.key.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    editor.append(&s.key);
    field(&editor, "Display _name", &s.name);
    s.price.set_input_purpose(gtk::InputPurpose::Digits);
    field(
        &editor,
        "_Price in V-Bucks   ·   50 to 5,000 in steps of 50",
        &s.price,
    );
    field(&editor, "_Short description", &s.short);
    s.description.set_wrap_mode(gtk::WrapMode::WordChar);
    s.description.set_accepts_tab(false);
    s.description.set_top_margin(10);
    s.description.set_left_margin(10);
    let desc = label("_Description");
    desc.set_use_underline(true);
    desc.set_mnemonic_widget(Some(&s.description));
    editor.append(&desc);
    let description = scroll(&s.description);
    description.set_min_content_height(90);
    editor.append(&description);
    let actions = gtk::Box::new(Horizontal, 10);
    let settings = gtk::Button::with_mnemonic("S_ettings");
    let parent = win.downgrade();
    let weak = Rc::downgrade(&s);
    settings.connect_clicked(move |_| {
        if let (Some(w), Some(state)) = (parent.upgrade(), weak.upgrade()) {
            details::open(&state, &w)
        }
    });
    let groups = gtk::Button::with_mnemonic("Placement");
    let parent = win.downgrade();
    let weak = Rc::downgrade(&s);
    groups.connect_clicked(move |_| {
        if let (Some(w), Some(state)) = (parent.upgrade(), weak.upgrade()) {
            details::groups(&state, &w)
        }
    });
    actions.append(&groups);
    actions.append(&settings);
    actions.append(&s.membership);
    actions.append(&s.remove);
    editor.append(&actions);
    let state = Rc::downgrade(&s);
    s.membership.connect_clicked(move |_| {
        if let Some(s) = state.upgrade() {
            s.mutate(Draft::membership, false);
        }
    });
    let state = Rc::downgrade(&s);
    let parent = win.downgrade();
    s.remove.connect_clicked(move |_| {
        let (Some(s), Some(parent)) = (state.upgrade(), parent.upgrade()) else {return};
        if !s.ready() { return; }
        let revision = s.draft.borrow().revision;
        let selection = s.draft.borrow().selection.clone();
        s.editing.set(true);
        let dialog = gtk::MessageDialog::builder()
            .transient_for(&parent)
            .modal(true)
            .text(format!("Remove {} from the draft?", s.name.text()))
            .secondary_text("This also removes child offers and retires their Verse keys. Existing bundle references may prevent removal.")
            .build();
        dialog.add_button("Cancel", ResponseType::Cancel);
        dialog.add_button("Remove", ResponseType::Accept);
        dialog.set_default_response(ResponseType::Cancel);
        dialog.connect_response(move |dialog, response| {
            dialog.close();
            s.editing.set(false);
            if response == ResponseType::Accept {
                if s.draft.borrow().revision != revision || s.draft.borrow().selection != selection {
                    s.status.set_text("The selection changed. Review the record before removing it.");
                    return;
                }
                s.mutate(Draft::remove, false);
            }
        });
        dialog.present();
    });
    let buttons = gtk::Box::new(Horizontal, 10);
    let undo = gtk::Button::with_mnemonic("_Undo");
    let validate = gtk::Button::with_mnemonic("_Validate");
    let preview = gtk::Button::with_mnemonic("Ve_rse preview");
    let apply = gtk::Button::with_mnemonic("_Apply draft");
    apply.add_css_class("suggested-action");
    for b in [&undo, &validate, &preview, &apply] {
        buttons.append(b)
    }
    editor.append(&buttons);
    split.set_end_child(Some(&scroll(&editor)));
    let bar = gtk::Box::new(Horizontal, 10);
    bar.set_margin_start(16);
    bar.set_margin_end(16);
    bar.set_margin_top(8);
    bar.set_margin_bottom(8);
    s.endpoint.set_hexpand(true);
    s.endpoint.set_selectable(true);
    s.endpoint.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    bar.append(&s.endpoint);
    for (button, action) in [("_Sync draft", 0), ("_Restore", 1), ("Approve _save", 2)] {
        let b = gtk::Button::with_mnemonic(button);
        let parent = win.downgrade();
        let state = s.clone();
        b.connect_clicked(move |_| {
            let Some(parent) = parent.upgrade() else {
                return;
            };
            if !state.ready() {
                return;
            }
            let d = state.draft.borrow();
            let revision = d.revision;
            let Some(path) = d.managed_path().map(PathBuf::from) else {
                state
                    .status
                    .set_text("Select an existing managed file first.");
                return;
            };
            let title = match action {
                0 if d.first_source() => {
                    "Create the first managed Verse file with a recovery record?"
                }
                0 => "Sync this draft to disk with a backup?",
                1 => "Restore the last backup and discard this draft?",
                _ => "Approve one agent save of this revision for 25 seconds?",
            };
            let dialog = gtk::MessageDialog::builder()
                .transient_for(&parent)
                .modal(true)
                .text(title)
                .secondary_text(path.to_string_lossy().as_ref())
                .build();
            dialog.add_button("Cancel", ResponseType::Cancel);
            dialog.add_button("Confirm", ResponseType::Accept);
            dialog.set_default_response(ResponseType::Cancel);
            let state = state.clone();
            dialog.connect_response(move |dlg, response| {
                dlg.close();
                if response != ResponseType::Accept || !state.ready() {
                    return;
                }
                let run = || -> Result<()> {
                    let mut draft = state.draft.borrow_mut();
                    if draft.revision != revision || draft.managed_path() != Some(path.as_path()) {
                        return Err("The reviewed draft changed.".into());
                    }
                    if action == 1 {
                        let last = state.recovery.borrow();
                        let root = last.as_ref().ok_or("No recovery point in this window")?;
                        return draft.restore_from(root);
                    }
                    let parent = glib::user_data_dir().join("utm5-preview").join("recovery");
                    std::fs::create_dir_all(&parent)?;
                    let dir = parent.join(
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)?
                            .as_nanos()
                            .to_string(),
                    );
                    if action == 2 {
                        state
                            .agent
                            .borrow_mut()
                            .as_mut()
                            .ok_or("Agent access is off")?
                            .approve_save(&draft, dir.clone())?;
                    } else {
                        draft.sync_to(&dir)?;
                    }
                    *state.recovery.borrow_mut() = Some(dir);
                    Ok(())
                };
                match run() {
                    Ok(()) => {
                        state.refresh();
                        state.status.set_text(match action {
                            0 => "Managed source saved locally. Compile separately.",
                            1 => "Previous source restored.",
                            _ => "One save approved for 25 seconds.",
                        })
                    }
                    Err(e) => state.status.set_text(&e.to_string()),
                }
            });
            dialog.present();
        });
        bar.append(&b);
    }
    outer.append(&bar);
    outer.append(&split);
    s.status.set_margin_start(20);
    s.status.set_margin_bottom(12);
    s.status.set_wrap(true);
    s.status.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    s.status.set_selectable(true);
    s.status.set_accessible_role(gtk::AccessibleRole::Status);
    outer.append(&s.status);
    win.set_child(Some(&outer));
    for entry in [&s.name, &s.short, &s.price] {
        let state = Rc::downgrade(&s);
        entry.connect_changed(move |_| {
            if let Some(s) = state.upgrade() {
                if !s.updating.get() {
                    s.search.set_sensitive(!s.pending());
                }
            }
        });
    }
    let state = Rc::downgrade(&s);
    s.description.buffer().connect_changed(move |_| {
        if let Some(s) = state.upgrade() {
            if !s.updating.get() {
                s.search.set_sensitive(!s.pending());
            }
        }
    });
    let state = Rc::downgrade(&s);
    s.search.connect_changed(move |_| {
        if let Some(s) = state.upgrade() {
            if s.ready() {
                s.refresh()
            }
        }
    });
    let state = Rc::downgrade(&s);
    s.list.connect_row_selected(move |list, row| {
        let Some(s) = state.upgrade() else { return };
        if s.updating.get() {
            return;
        }
        let Some(row) = row else { return };
        if !s.ready() {
            s.updating.set(true);
            let previous = s
                .ids
                .borrow()
                .iter()
                .position(|id| *id == s.draft.borrow().selection);
            list.select_row(previous.and_then(|i| list.row_at_index(i as i32)).as_ref());
            s.updating.set(false);
            return;
        }
        if let Some(id) = s.ids.borrow().get(row.index() as usize).cloned() {
            s.draft.borrow_mut().selection = id;
            s.updating.set(true);
            s.show();
            s.updating.set(false);
        };
    });
    for (button, save) in [(open, false), (export, true)] {
        let state = s.clone();
        let parent = win.downgrade();
        button.connect_clicked(move |_| {
            if let Some(w) = parent.upgrade() {
                state.choose(&w, save)
            }
        });
    }
    for (button, revert) in [(undo, true), (apply, false)] {
        let state = s.clone();
        button.connect_clicked(move |_| {
            if let Err(e) = state.change(revert) {
                state.status.set_text(&e.to_string())
            }
        });
    }
    let state = s.clone();
    let parent = win.downgrade();
    validate.connect_clicked(move |_| {
        if !state.ready() {
            return;
        }
        let report = edit::validate(&state.draft.borrow().data);
        let detail = utm_desktop::report::summary(&report);
        if detail.is_empty() {
            state
                .status
                .set_text("Catalog checks passed. Compilation remains unverified.")
        } else if let Some(parent) = parent.upgrade() {
            state
                .status
                .set_text("Review the catalog findings before syncing.");
            review(&parent, "Catalog validation", &detail, false);
        }
    });
    let state = s.clone();
    let parent = win.downgrade();
    preview.connect_clicked(move |_| {
        if !state.ready() {
            return;
        }
        let Some(parent) = parent.upgrade() else {
            return;
        };
        match state.draft.borrow().preview() {
            Ok(code) => review(&parent, "Verse preview · Read only", &code, true),
            Err(e) => state.status.set_text(&e.to_string()),
        }
    });
    let state = s.clone();
    win.connect_close_request(move |w| {
        if !state.pending() && !state.draft.borrow().dirty {
            return glib::Propagation::Proceed;
        }
        let dialog = gtk::MessageDialog::builder()
            .transient_for(w)
            .modal(true)
            .text("Discard unsaved changes?")
            .build();
        dialog.add_button("Keep editing", ResponseType::Cancel);
        dialog.add_button("Discard", ResponseType::Accept);
        dialog.set_default_response(ResponseType::Cancel);
        let parent = w.downgrade();
        dialog.connect_response(move |d, r| {
            d.close();
            if r == ResponseType::Accept {
                if let Some(w) = parent.upgrade() {
                    w.destroy()
                }
            }
        });
        dialog.present();
        glib::Propagation::Stop
    });
    s.refresh();
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let Some(path) = args.first().filter(|v| *v != "--smoke") {
        let path = PathBuf::from(path);
        let open = || -> Result<()> {
            let draft = Draft::open(&path)?;
            if let [_, flag, port] = args.as_slice() {
                if flag != "--agent-port" {
                    return Err("Expected --agent-port".into());
                }
                let agent = utm_desktop::agent::Agent::start(
                    &path,
                    port.to_string_lossy().parse()?,
                    || {},
                )?;
                *s.agent.borrow_mut() = Some(agent);
                let weak = Rc::downgrade(&s);
                glib::timeout_add_local(std::time::Duration::from_millis(150), move || {
                    let Some(state) = weak.upgrade() else {
                        return glib::ControlFlow::Break;
                    };
                    let pending =
                        state.editing.get() || state.pending() || state.chooser.borrow().is_some();
                    let mut agent = state.agent.borrow_mut();
                    let Some(agent) = agent.as_mut() else {
                        return glib::ControlFlow::Break;
                    };
                    let mut d = state.draft.borrow_mut();
                    let old = d.revision;
                    agent.pump(&mut d, pending);
                    let label = format!(
                        "{}   ·   {}   ·   {}",
                        if agent.active { "Agent active" } else { "MCP" },
                        agent.endpoint,
                        agent.revision(&d)
                    );
                    if state.endpoint.text().as_str() != label {
                        state.endpoint.set_text(&label)
                    }
                    let changed = d.revision != old;
                    drop(d);
                    if changed {
                        state.refresh();
                        state.status.set_text("Shared catalog updated.");
                    }
                    glib::ControlFlow::Continue
                });
            }
            *s.descriptor.borrow_mut() = Some(path.clone());
            *s.draft.borrow_mut() = draft;
            s.refresh();
            Ok(())
        };
        match open() {
            Ok(()) => s
                .status
                .set_text("Local catalog open. Wine editor integration is unverified."),
            Err(e) => s.status.set_text(&format!("Could not open project. {e}")),
        }
    }
    win.present();
    if std::env::args().nth(1).as_deref() == Some("--smoke") {
        glib::idle_add_local_once(move || {
            assert_eq!(s.name.text().as_str(), "Explorer Pass");
            assert_eq!(s.ids.borrow().len(), 4);
            s.search.set_text("PASS_ALT");
            assert_eq!(s.draft.borrow().selection, "alt");
            s.search.set_text("no results expected");
            assert!(!s.name.is_sensitive());
            s.search.set_text("");
            assert_eq!(s.name.text().as_str(), "Explorer Pass");
            s.price.set_text("125");
            assert!(s.change(false).is_err());
            s.list.select_row(s.list.row_at_index(1).as_ref());
            assert_eq!(s.draft.borrow().selection, "pass");
            assert_eq!(s.price.text().as_str(), "125");
            s.change(true).unwrap();
            assert_eq!(s.price.text().as_str(), "500");
            s.price.set_text("550");
            s.change(false).unwrap();
            assert!(s
                .draft
                .borrow()
                .preview()
                .unwrap()
                .contains("historic_price<public>:float = 550.0"));
            s.change(true).unwrap();
            assert_eq!(s.price.text().as_str(), "500");
            s.mutate(|d| d.add("durable"), true);
            assert_eq!(s.ids.borrow().len(), 5);
            s.membership.emit_clicked();
            assert!(s.membership.label().unwrap().starts_with("Hide"));
            s.mutate(Draft::remove, false);
            assert_eq!(s.ids.borrow().len(), 4);
            println!("GTK smoke passed");
            win.destroy();
        });
    }
}
fn main() -> glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id("net.adeptinteractive.UtmOfflinePreview")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(build);
    app.run_with_args(&["utm-linux"])
}
