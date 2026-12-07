use super::*;
use crate::app::files::toggle_in;

impl State {
    pub(crate) fn save_fragment(&mut self) {
        let (Some(i), Some(a), Some(b)) = (self.index, self.a, self.b) else {
            return;
        };
        if b - a < 0.05 {
            return;
        }
        let typed = self.edit.text.trim().to_string();
        let Some(song) = self.lib.songs.get_mut(i) else {
            return;
        };
        let name = if typed.is_empty() {
            t!("Fragmento %{n}", n = song.fragments.len() + 1).to_string()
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
        match self.editing {
            Some(e) if e < song.fragments.len() => {
                song.fragments[e] = fragment;
                self.status = t!("Fragmento actualizado.").to_string();
            }
            _ => {
                song.fragments.push(fragment);
                self.status = t!("Fragmento guardado.").to_string();
            }
        }
        self.lib.save();
        self.editing = None;
        self.edit = TextEdit::new("");
        self.tag_edit = TextEdit::new("");
    }

    /// Loads a saved fragment into the selection, to change its A-B, speed or name and update it.
    pub(crate) fn edit_fragment(&mut self, i: usize) {
        let Some(f) = self.song().and_then(|s| s.fragments.get(i)).cloned() else {
            return;
        };
        self.a = Some(f.a);
        self.b = Some(f.b);
        self.looping = true;
        self.focus_range(f.a, f.b);
        self.editing = Some(i);
        self.edit.text = f.name;
        self.tag_edit.text = f.tags.join(", ");
        self.sync_engine();
        self.status =
            t!("Editando: mueve A o B, cambia el nombre o la velocidad y pulsa Actualizar.").to_string();
    }

    pub(crate) fn cancel_edit(&mut self) {
        self.editing = None;
        self.edit = TextEdit::new("");
        self.tag_edit = TextEdit::new("");
        self.status.clear();
    }

    pub(crate) fn use_fragment(&mut self, i: usize) {
        let Some(f) = self.song().and_then(|s| s.fragments.get(i)).cloned() else {
            return;
        };
        self.a = Some(f.a);
        self.b = Some(f.b);
        self.looping = true;
        self.focus_range(f.a, f.b);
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
        let t = self.playhead;
        self.song()
            .and_then(|s| s.fragments.iter().position(|f| f.a < t && t < f.b))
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
