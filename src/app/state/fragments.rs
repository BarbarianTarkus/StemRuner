use super::*;
use crate::app::files::toggle_in;

impl State {
    pub(crate) fn save_fragment(&mut self, tx: &mut Tx) {
        let (Some(i), Some(a), Some(b)) = (self.index, self.a, self.b) else {
            return;
        };
        if b - a < 0.05 {
            return;
        }
        let typed = self
            .draft
            .as_ref()
            .unwrap_or(&self.edit)
            .text
            .trim()
            .to_string();
        let name = if typed.is_empty() {
            self.next_fragment_name()
        } else {
            typed
        };
        let fragment = library::Fragment {
            name,
            a,
            b,
            speed: self.speed,
            tags: library::parse_tags(&self.tag_edit.text),
        };
        let Some(song) = self.lib.songs.get_mut(i) else {
            return;
        };
        let mut updated = false;
        let slot = match self.editing {
            Some(e) if e < song.fragments.len() => {
                song.fragments[e] = fragment;
                updated = true;
                e
            }
            _ => {
                song.fragments.push(fragment);
                song.fragments.len() - 1
            }
        };
        self.active_frag = Some(slot);
        self.lib.save();
        self.editing = None;
        self.draft = None;
        self.renaming = None;
        self.tuning = None;
        self.edit = TextEdit::new("");
        self.tag_edit = TextEdit::new("");
        let name = self
            .song()
            .and_then(|song| song.fragments.get(slot))
            .map_or_else(String::new, |f| f.name.clone());
        let text = if updated {
            t!("«%{name}» actualizado.", name = name)
        } else {
            t!("«%{name}» guardado.", name = name)
        };
        self.notice(text, tx);
    }

    /// "Fragmento N" with the first number nobody has taken, so deleting one never repeats a name.
    pub(crate) fn next_fragment_name(&self) -> String {
        let name = |n: usize| t!("Fragmento %{n}", n = n).to_string();
        let song = self.song();
        let taken = |n: usize| {
            let candidate = name(n);
            song.is_some_and(|s| s.fragments.iter().any(|f| f.name.trim() == candidate))
        };
        let n = (1..usize::MAX).find(|&n| !taken(n)).unwrap_or(1);
        name(n)
    }

    /// Asks for a name over the selection the drag just drew, prefilled for a quick Enter.
    pub(crate) fn open_draft(&mut self) {
        let (Some(a), Some(b)) = (self.a, self.b) else {
            return;
        };
        if self.song().is_none() || b - a < 0.05 {
            return;
        }
        // a fresh stretch is a new fragment: it must not overwrite the one being edited
        self.editing = None;
        self.renaming = None;
        if self.draft.is_none() {
            let name = self.next_fragment_name();
            let mut field = TextEdit::new(name);
            field.set_selection(0, field.text.len());
            field.focused = true;
            self.draft = Some(field);
        }
    }

    pub(crate) fn close_draft(&mut self) {
        self.draft = None;
    }

    /// Picks a saved fragment: its span becomes the A-B selection, it lights up, nothing moves.
    pub(crate) fn select_fragment(&mut self, i: usize, tx: &mut Tx) {
        let Some((name, a, b)) = self
            .song()
            .and_then(|song| song.fragments.get(i))
            .map(|f| (f.name.clone(), f.a, f.b))
        else {
            return;
        };
        self.a = Some(a);
        self.b = Some(b);
        self.active_frag = Some(i);
        self.draft = None;
        self.renaming = None;
        self.sync_engine();
        self.notice(
            t!(
                "Fragmento «%{name}» seleccionado · %{a}–%{b}",
                name = name,
                a = crate::view::timecode(a),
                b = crate::view::timecode(b)
            ),
            tx,
        );
    }

    /// The saved fragment whose span holds `t`, the last one painted when spans overlap.
    pub(crate) fn fragment_at(&self, t: f64) -> Option<usize> {
        self.song()
            .and_then(|song| song.fragments.iter().rposition(|f| f.a <= t && t <= f.b))
    }

    /// Types a fragment's name in its own chip.
    pub(crate) fn start_rename(&mut self, i: usize) {
        let Some((name, a, b)) = self
            .song()
            .and_then(|song| song.fragments.get(i))
            .map(|f| (f.name.clone(), f.a, f.b))
        else {
            return;
        };
        self.reveal_span(a, b);
        let mut field = TextEdit::new(name);
        field.set_selection(0, field.text.len());
        self.rename = field;
        self.renaming = Some(i);
    }

    pub(crate) fn commit_rename(&mut self) {
        let Some(i) = self.renaming else {
            return;
        };
        let name = self.rename.text.trim().to_string();
        let mut changed = false;
        if !name.is_empty()
            && let Some(song) = self.index.and_then(|idx| self.lib.songs.get_mut(idx))
            && let Some(f) = song.fragments.get_mut(i)
        {
            f.name = name;
            changed = true;
        }
        if changed {
            self.lib.save();
        }
        self.renaming = None;
        self.rename = TextEdit::new("");
    }

    pub(crate) fn cancel_rename(&mut self) {
        self.renaming = None;
        self.rename = TextEdit::new("");
    }

    /// Opens the Fragments tab on this fragment, ready to change its tags or speed.
    pub(crate) fn reveal_fragment(&mut self, i: usize, tx: &mut Tx) {
        self.side_tab = SideTab::Fragments;
        self.sidebar_open = true;
        // a narrow window shows the panel as a drawer; a wide one already has it
        self.sidebar_drawer = true;
        self.edit_fragment(i, tx);
    }

    /// Moves one end of a saved fragment to `t`; the selection follows when it is the active one.
    pub(crate) fn move_fragment_edge(&mut self, i: usize, left: bool, t: f64) {
        // a fragment on the bench keeps its ends until Actualizar
        if self.editing == Some(i) {
            return;
        }
        let dur = self.duration();
        let span = self
            .index
            .and_then(|idx| self.lib.songs.get_mut(idx))
            .and_then(|song| song.fragments.get_mut(i))
            .map(|f| {
                if left {
                    f.a = t.clamp(0.0, (f.b - 0.05).max(0.0));
                } else {
                    f.b = t.clamp(f.a + 0.05, dur.max(f.a + 0.05));
                }
                (f.a, f.b)
            });
        if let Some((a, b)) = span
            && self.active_frag == Some(i)
        {
            self.a = Some(a);
            self.b = Some(b);
            self.sync_engine();
        }
    }

    /// Loads a saved fragment into the selection, to change its A-B, speed or name and update it.
    pub(crate) fn edit_fragment(&mut self, i: usize, tx: &mut Tx) {
        let Some(f) = self.song().and_then(|s| s.fragments.get(i)).cloned() else {
            return;
        };
        self.a = Some(f.a);
        self.b = Some(f.b);
        self.looping = true;
        self.focus_range(f.a, f.b);
        self.editing = Some(i);
        self.active_frag = Some(i);
        self.draft = None;
        self.edit.text = f.name.clone();
        self.tag_edit.text = f.tags.join(", ");
        self.sync_engine();
        self.tuning = None;
        self.notice(t!("Editando «%{name}».", name = f.name), tx);
    }

    pub(crate) fn cancel_edit(&mut self) {
        self.editing = None;
        self.tuning = None;
        self.edit = TextEdit::new("");
        self.tag_edit = TextEdit::new("");
        self.status.clear();
    }

    /// Types the exact second of A (or B) in the editing banner.
    pub(crate) fn start_tune(&mut self, edge_b: bool) {
        let at = if edge_b { self.b } else { self.a };
        let Some(at) = at else {
            return;
        };
        let mut field = TextEdit::new(format!("{at:.2}"));
        field.set_selection(0, field.text.len());
        field.focused = true;
        self.tuning = Some((edge_b, field));
    }

    /// Applies the typed second, keeping the 20 ms gap and the song's length.
    pub(crate) fn commit_tune(&mut self) {
        let Some((edge_b, field)) = self.tuning.take() else {
            return;
        };
        let Ok(at) = field.text.trim().replace(',', ".").parse::<f64>() else {
            return;
        };
        if !at.is_finite() {
            return;
        }
        self.move_selection_edge(edge_b, at);
        self.sync_engine();
    }

    pub(crate) fn cancel_tune(&mut self) {
        self.tuning = None;
    }

    /// Moves one end of the selection, keeping the 20 ms gap the overlap checks assume.
    pub(crate) fn move_selection_edge(&mut self, edge_b: bool, t: f64) {
        if edge_b {
            if let Some(a) = self.a {
                self.b = Some(t.max(a + 0.02));
            }
        } else if let Some(b) = self.b {
            self.a = Some(t.clamp(0.0, (b - 0.02).max(0.0)));
        }
        // the edge of the fragment being practiced is that fragment's own edge; one being
        // edited keeps its ends until Actualizar
        if self.editing.is_none()
            && let Some(i) = self.active_frag
            && let Some(at) = if edge_b { self.b } else { self.a }
        {
            self.move_fragment_edge(i, !edge_b, at);
        }
    }

    pub(crate) fn use_fragment(&mut self, i: usize) {
        let Some(f) = self.song().and_then(|s| s.fragments.get(i)).cloned() else {
            return;
        };
        self.a = Some(f.a);
        self.b = Some(f.b);
        self.looping = true;
        self.focus_range(f.a, f.b);
        self.active_frag = Some(i);
        self.draft = None;
        self.seek(f.a);
        self.ensure_engine();
        self.sync_engine();
        if let Some(e) = &self.engine {
            e.play(true);
            self.playing = true;
        }
    }

    pub(crate) fn remove_fragment(&mut self, i: usize) {
        let Some(song) = self.index.and_then(|idx| self.lib.songs.get_mut(idx)) else {
            return;
        };
        if i < song.fragments.len() {
            song.fragments.remove(i);
            self.lib.save();
        }
        match self.editing {
            Some(e) if e == i => self.cancel_edit(),
            Some(e) if e > i => self.editing = Some(e - 1),
            _ => {}
        }
        match self.active_frag {
            Some(a) if a == i => self.active_frag = None,
            Some(a) if a > i => self.active_frag = Some(a - 1),
            _ => {}
        }
        match self.renaming {
            Some(r) if r == i => self.cancel_rename(),
            Some(r) if r > i => self.renaming = Some(r - 1),
            _ => {}
        }
        self.frag_sel.retain(|&j| j != i);
    }

    /// Marks or unmarks a library row for the bulk actions.
    pub(crate) fn toggle_song_sel(&mut self, i: usize) {
        toggle_in(&mut self.song_sel, i);
    }

    /// Marks or unmarks a fragment row for the bulk actions.
    pub(crate) fn toggle_frag_sel(&mut self, i: usize) {
        toggle_in(&mut self.frag_sel, i);
    }

    /// Drops every marked song from the library in one go.
    pub(crate) fn bulk_remove_songs(&mut self) {
        let mut ids = self.song_sel.clone();
        self.song_sel.clear();
        ids.sort_unstable();
        ids.dedup();
        for i in ids.into_iter().rev() {
            self.remove_song(i);
        }
    }

    /// Deletes the marked fragments.
    pub(crate) fn bulk_remove_fragments(&mut self) {
        let mut ids = self.frag_sel.clone();
        self.frag_sel.clear();
        ids.sort_unstable();
        ids.dedup();
        for i in ids.into_iter().rev() {
            self.remove_fragment(i);
        }
    }

    /// Deletes the marked fragments and keeps one that runs from the first A to the last B.
    pub(crate) fn bulk_merge_fragments(&mut self) {
        let ids = self.frag_sel.clone();
        self.frag_sel.clear();
        self.merge_fragments(&ids);
    }

    /// Joins fragments into the first one, spanning all of them.
    pub(crate) fn merge_fragments(&mut self, ids: &[usize]) {
        let mut ids = ids.to_vec();
        ids.sort_unstable();
        ids.dedup();
        let Some(song) = self.index.and_then(|idx| self.lib.songs.get_mut(idx)) else {
            return;
        };
        let parts: Vec<_> = ids
            .iter()
            .filter_map(|&i| song.fragments.get(i).cloned())
            .collect();
        if parts.len() < 2 || parts.len() != ids.len() {
            return;
        }
        let mut merged = parts[0].clone();
        merged.a = parts.iter().map(|f| f.a).fold(f64::MAX, f64::min);
        merged.b = parts.iter().map(|f| f.b).fold(f64::MIN, f64::max);
        for f in &parts[1..] {
            for tag in &f.tags {
                if !merged.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                    merged.tags.push(tag.clone());
                }
            }
        }
        let keep = ids[0];
        for &i in ids.iter().rev() {
            if i < song.fragments.len() {
                song.fragments.remove(i);
            }
        }
        let at = keep.min(song.fragments.len());
        song.fragments.insert(at, merged);
        self.lib.save();
        self.join_sel.clear();
        self.editing = None;
        self.active_frag = None;
        self.renaming = None;
        self.edit = TextEdit::new("");
        self.tag_edit = TextEdit::new("");
        let secs = self
            .song()
            .and_then(|s| s.fragments.get(at))
            .map_or(0.0, |f| f.b - f.a);
        self.status = t!("%{n} fragmentos unidos en uno de %{secs} s.", n = ids.len(), secs = format!("{secs:.1}")).to_string();
    }

    /// The saved fragment the cursor is inside, if any.
    pub(crate) fn fragment_at_cursor(&self) -> Option<usize> {
        self.fragment_at(self.playhead)
    }

    /// Cuts the fragment under the cursor in two, at the cursor.
    pub(crate) fn cut_at_cursor(&mut self) {
        match self.fragment_at_cursor() {
            Some(i) => self.split_fragment(i, self.playhead),
            None => self.status = t!("Pon el cursor dentro de un fragmento para cortarlo.").to_string(),
        }
    }

    /// Breaks fragment `i` in two at `at`; both halves keep the name, tags and speed.
    pub(crate) fn split_fragment(&mut self, i: usize, at: f64) {
        let Some(song) = self.index.and_then(|idx| self.lib.songs.get_mut(idx)) else {
            return;
        };
        let Some(f) = song.fragments.get(i).cloned() else {
            return;
        };
        if at <= f.a + 0.05 || at >= f.b - 0.05 {
            self.status = t!("El cursor debe quedar dentro del fragmento.").to_string();
            return;
        }
        // "riff" becomes "riff · parte 1 / parte 2"; cutting a half moves on to parte 3.
        // Older names may say "part" instead, so both separators are accepted.
        let (base, half) = [" · parte ", " · part "]
            .iter()
            .find_map(|sep| f.name.rsplit_once(sep))
            .map_or_else(
                || (f.name.clone(), 0),
                |(base, n)| (base.to_string(), n.parse::<u32>().unwrap_or(1)),
            );
        let part = |n: u32| format!("{base}{}", t!(" · parte %{n}", n = n));
        let (left_name, right_name) = if half == 0 {
            (part(1), part(2))
        } else {
            (f.name.clone(), part(half + 1))
        };
        let left = library::Fragment {
            name: left_name,
            b: at,
            ..f.clone()
        };
        let right = library::Fragment {
            name: right_name,
            a: at,
            ..f.clone()
        };
        song.fragments[i] = left;
        song.fragments.insert(i + 1, right);
        // the strip's marks and the fragment being edited follow their fragment
        for j in self.join_sel.iter_mut() {
            if *j > i {
                *j += 1;
            }
        }
        if let Some(e) = self.editing
            && e > i
        {
            self.editing = Some(e + 1);
        }
        if let Some(a) = self.active_frag
            && a > i
        {
            self.active_frag = Some(a + 1);
        }
        self.renaming = None;
        self.lib.save();
        self.status = t!("Fragmento partido en %{secs} s.", secs = format!("{at:.1}")).to_string();
    }

    /// Marks or unmarks a fragment for the joined loop.
    pub(crate) fn toggle_join(&mut self, i: usize) {
        match self.join_sel.iter().position(|&j| j == i) {
            Some(pos) => {
                self.join_sel.remove(pos);
            }
            None => self.join_sel.push(i),
        }
    }

    /// From the first marked fragment's A to the last one's B.
    pub(crate) fn join_span(&self) -> Option<(f64, f64)> {
        let song = self.song()?;
        let mut lo = f64::MAX;
        let mut hi = f64::MIN;
        for &i in &self.join_sel {
            if let Some(f) = song.fragments.get(i) {
                lo = lo.min(f.a);
                hi = hi.max(f.b);
            }
        }
        (hi > lo).then_some((lo, hi))
    }

    /// Loops the marked fragments as one stretch, from the first A to the last B.
    pub(crate) fn play_joined(&mut self) {
        let Some((a, b)) = self.join_span() else {
            return;
        };
        self.a = Some(a);
        self.b = Some(b);
        self.looping = true;
        self.focus_range(a, b);
        self.seek(a);
        self.draft = None;
        self.sync_engine();
        if !self.playing {
            self.play_pause();
        }
    }

    /// The distinct tags of the song's fragments, in the order they appear.
    pub(crate) fn fragment_tags(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if let Some(song) = self.song() {
            for f in &song.fragments {
                for tag in &f.tags {
                    if !out.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                        out.push(tag.clone());
                    }
                }
            }
        }
        out
    }
}
