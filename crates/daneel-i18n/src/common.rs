//! Words more than one surface says: the panel, the menus, the palette and the settings.

crate::texts! {
    COMMON = "shared (panel, menus, palette, settings)";

    /// a brief message: the selected row moved between the key and what it does, so nothing was done
    SLID = "what was selected left the list: press again for this one", "lo elegido ha salido de la lista: vuelve a pulsar para este", "zaznaczone zniknęło z listy: naciśnij ponownie, by wybrać to";
    /// where nothing waits only because no host has answered since the service started (palette, panel, menus)
    NO_HOST_ANSWERED = "no host has answered yet", "aún no ha respondido ningún equipo", "żaden komputer jeszcze nie odpowiedział";
    /// where nothing waits and every host has answered with an error (palette, panel, menus)
    NO_HOST_ANSWERS = "no host answers", "ningún equipo responde", "żaden komputer nie odpowiada";

    @plural NOTHING_YET "where nothing waits yet because {0} hosts have not answered since the service started (palette, panel, menus)" = ["nothing yet · {0} host not read", "nothing yet · {0} hosts not read"], ["nada aún · {0} equipo sin leer", "nada aún · {0} equipos sin leer"], ["jeszcze nic · {0} komputer nieodczytany", "jeszcze nic · {0} komputery nieodczytane", "jeszcze nic · {0} komputerów nieodczytanych"];
}
