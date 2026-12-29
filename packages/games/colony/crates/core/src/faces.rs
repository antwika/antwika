//! Faces and hearts: what a dwarf feels, shown over it (D-83).

antwika_abi::reads! {
    /// The components `faces` reads.
    pub struct FacesReads {
        attached: crate::Attached,
        mood: crate::Mood,
        regard: crate::Regard,
        dead: crate::Dead,
        walker: crate::Walker,
        fond: crate::Fond,
    }
}

antwika_abi::writes! {
    /// The components `faces` writes.
    pub struct FacesWrites {
        face: crate::Face,
        hide: crate::Hide,
    }
}
