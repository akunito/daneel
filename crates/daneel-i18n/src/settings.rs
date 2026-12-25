//! The settings popup (boards 37–40): its frame, the hosts table, the token table, the pending column and the `said` messages. Keys, file
//! names, config values, `daneel ...` commands and key glyphs stay as they are typed; the words around them are this table's. Spanish: Spain,
//! tú; Polish: a draft until a speaker reviews it.

crate::texts! {
    SETTINGS = "the settings popup (daneel settings)";

    /// section title, in the left rail and the narrow header
    SEC_GENERAL [same] = "General", "General", "Ogólne";
    /// section title, in the left rail and the narrow header
    SEC_HOSTS = "Hosts", "Equipos", "Komputery";
    /// section title, in the left rail and the narrow header
    SEC_BAR = "Bar", "Barra", "Pasek";
    /// section title, in the left rail and the narrow header
    SEC_MOUSE = "Mouse & drag", "Ratón y arrastre", "Mysz i przeciąganie";
    /// section title, in the left rail and the narrow header
    SEC_KEYS = "Keys", "Teclas", "Klawisze";
    /// section title, in the left rail and the narrow header
    SEC_THEME = "Theme", "Tema", "Motyw";
    /// section title, in the left rail and the narrow header
    SEC_MOTION = "Motion", "Movimiento", "Ruch";
    /// section title, in the left rail and the narrow header
    SEC_NOTIFICATIONS = "Notifications", "Notificaciones", "Powiadomienia";
    /// section title, in the left rail and the narrow header
    SEC_PRIVACY = "Privacy & export", "Privacidad y exportación", "Prywatność i eksport";
    /// section title, in the left rail and the narrow header
    SEC_PLUGINS = "Plugins", "Complementos", "Wtyczki";
    /// section title, in the left rail and the narrow header
    SEC_ADVANCED = "Advanced", "Avanzado", "Zaawansowane";
    /// the section's word as the header and the main head draw it (`daneel settings › bar`)
    SEC_GENERAL_W [same] = "general", "general", "ogólne";
    /// the section's word as the header and the main head draw it
    SEC_HOSTS_W = "hosts", "equipos", "komputery";
    /// the section's word as the header and the main head draw it
    SEC_BAR_W = "bar", "barra", "pasek";
    /// the section's word as the header and the main head draw it
    SEC_MOUSE_W = "mouse", "ratón", "mysz";
    /// the section's word as the header and the main head draw it
    SEC_KEYS_W = "keys", "teclas", "klawisze";
    /// the section's word as the header and the main head draw it
    SEC_THEME_W = "theme", "tema", "motyw";
    /// the section's word as the header and the main head draw it
    SEC_MOTION_W = "motion", "movimiento", "ruch";
    /// the section's word as the header and the main head draw it
    SEC_NOTIFICATIONS_W = "notifications", "notificaciones", "powiadomienia";
    /// the section's word as the header and the main head draw it
    SEC_PRIVACY_W = "privacy", "privacidad", "prywatność";
    /// the section's word as the header and the main head draw it
    SEC_PLUGINS_W = "plugins", "complementos", "wtyczki";
    /// the section's word as the header and the main head draw it
    SEC_ADVANCED_W = "advanced", "avanzado", "zaawansowane";

    /// source cell and the layers rail: a key set in this machine's own table
    MACHINE_TABLE = "machine table", "tabla de equipo", "tabela komputera";
    /// scope column: a key set in local.toml
    SCOPE_LOCAL [same] = "local", "local", "lokalny";
    /// scope column: a key set in config.toml
    SCOPE_SHARED = "shared", "compartido", "współdzielony";
    /// scope column: a key set in this machine's table
    SCOPE_MACHINE = "machine", "equipo", "komputer";
    /// apply word (apply: open): a popup reads the change, no reload
    APPLY_OPEN = "open", "al abrir", "przy otwarciu";
    /// apply word (apply: restart): the service restarts
    APPLY_RESTART = "restart", "al reiniciar", "po restarcie";
    /// value cell: no key of the preset, or none assigned
    NONE = "none", "ninguna", "brak";
    /// hosts "on" cell: the host is asked
    ON = "on", "activado", "włączony";
    /// this machine's deliver cell: nothing to stream
    BUILT_IN = "built in", "integrado", "wbudowany";
    /// this machine's ssh cell
    THIS_MACHINE_NO_SSH = "this machine · no ssh", "este equipo · sin ssh", "ten komputer · brak ssh";
    /// source cell suffix: the file is Home Manager's (linked)
    NIX_TAG [same] = " · nix", " · nix", " · nix";
    /// scope column (locked): another program writes that file
    READ_ONLY = "read-only", "solo lectura", "tylko do odczytu";
    /// scope column (linked): Home Manager writes that file
    NIX_SCOPE [same] = "nix", "nix", "nix";
    /// source cell and layers rail: set nowhere, the built-in value
    DEFAULT = "default", "por defecto", "domyślne";
    /// last cell of a host being added
    ADDING = "adding", "añadiendo", "dodawanie";
    /// last cell of an added host, where both words fit
    ADDING_DOCTOR = "adding · doctor", "añadiendo · diagnóstico", "dodawanie · diagnostyka";

    /// header title; {0}: the section's word
    HEADER_TITLE = "daneel settings › {0}", "ajustes de daneel › {0}", "ustawienia daneel › {0}";
    /// header right hint, and the broken frame's
    ESC [same] = "esc", "esc", "esc";
    /// header "N under 4.5"; {0}: the ✗ mark, {1}: how many, {2}: the floor
    UNDER = "{0}{1} under {2}", "{0}{1} bajo {2}", "{0}{1} poniżej {2}";
    /// header install text: Home Manager writes the configuration
    HOME_MANAGER_INSTALL = "Home Manager install", "instalación de Home Manager", "instalacja Home Manager";
    /// header install text: a configuration of plain files
    FILES = "files", "archivos", "pliki";

    /// hosts table sub-line; {0}: the hosts count as "N host(s)", {1}: " · every one shared" or nothing. Its words are the table's heads
    /// (ON, help's WAKE_HELP, COLOUR; deliver is the configuration word, as DELIVER)
    HOSTS_SUBLINE = "{0} · order, alias, on, ssh, deliver, wake, colour{1}", "{0} · orden, alias, activado, ssh, deliver, despertar, color{1}", "{0} · kolejność, alias, włączony, ssh, deliver, obudź, kolor{1}";
    /// shared-keys label under the hosts table
    EVERY_HOST = "every host", "cada equipo", "każdy komputer";
    /// hosts sub-line suffix: every key of the table is shared
    EVERY_ONE_SHARED = " · every one shared", " · todos compartidos", " · wszystkie współdzielone";
    /// hosts source line; {0}: the file they all come from
    HOSTS_FROM = "hosts from {0}", "equipos de {0}", "komputery z {0}";
    /// a cut pending column's count line, the first keys left after it; {0}: how many
    MORE = "↓ {0} more", "↓ {0} más", "↓ {0} więcej";

    /// theme sub-line; {0}: the fields count as N_FIELDS says it, {1}: tokens count
    THEME_SUBLINE = "{0} · {1} tokens, no colour, glyphs, the contrast rule", "{0} · {1} tokens, sin color, glifos, la regla de contraste", "{0} · {1} tokens, bez kolorów, glify, zasada kontrastu";
    /// "N fields · panel keys" suffix
    PANEL_KEYS_SUFFIX = " · panel keys", " · teclas del tablero", " · klawisze tablicy";

    /// empty-search why (the / key empties the search)
    NO_KEY_MATCHES = "no key matches: / again to change the search", "ninguna clave coincide: / de nuevo para cambiar la búsqueda", "żaden klucz nie pasuje: / ponownie, by zmienić wyszukiwanie";
    /// empty plugins why
    NO_PLUGINS_YET = "no plugins yet", "aún no hay complementos", "nie ma jeszcze wtyczek";
    /// empty section why
    NO_KEY_OF_SECTION = "no key of this section is known", "no se conoce ninguna clave de esta sección", "żaden klucz tej sekcji nie jest znany";
    /// empty result line (a search)
    NO_MATCH = "no match", "sin coincidencia", "brak trafień";
    /// empty result line (a section with nothing)
    NOTHING_HERE_YET = "nothing here yet", "aún no hay nada aquí", "jeszcze nic tu nie ma";

    /// column head
    KEY_HEAD = "key", "clave", "klucz";
    /// column head
    VALUE_HEAD = "value", "valor", "wartość";
    /// column head
    SOURCE_HEAD = "source", "fuente", "źródło";
    /// column head
    SCOPE_HEAD = "scope", "ámbito", "zakres";
    /// note under a row; {0}: the key's doc, {1}: the default, {2}: the apply word
    ROW_NOTE = "{0} · default {1} · apply: {2}", "{0} · por defecto {1} · aplicar: {2}", "{0} · domyślnie {1} · zastosuj: {2}";
    /// capture note; {0}: the action's name, {1}: the keys kept
    CAPTURING = "{0}  {1}█  capturing · press the new key", "{0}  {1}█  capturando · pulsa la nueva tecla", "{0}  {1}█  przechwytywanie · naciśnij nowy klawisz";
    /// capture note (already its key); {0}: the ✓ mark
    ALREADY_ITS_KEY = "{0} already its key", "{0} ya es su tecla", "{0} jest już jej klawiszem";
    /// capture note (takes it); {0}: the ⚠ mark, {1}: the other action
    TAKES_IT_FROM = "{0} takes it from {1}", "{0} se la quita a {1}", "{0} zabiera ją z {1}";
    /// capture note (free); {0}: the ✓ mark, {1}: the key
    NO_OTHER_PANEL = "{0} no other panel action has {1}", "{0} ninguna otra acción del tablero tiene {1}", "{0} żadna inna akcja tablicy nie ma {1}";
    /// note under a wrong row; {0}: the ✗ mark, {1}: what is wrong
    APPLY_WAITS_UNTIL = "{0} {1} · Apply waits until it is", "{0} {1} · Aplicar espera a que esté bien", "{0} {1} · Zastosowanie czeka, aż będzie poprawne";
    /// locked-row note (a Nix file, local.toml free)
    SET_IN_NIX_WRITE = "set in Nix · ⏎ or E writes local.toml · y copy as Nix", "definido en Nix · ⏎ o E escribe local.toml · y copiar como Nix", "ustawione w Nix · ⏎ lub E zapisuje local.toml · y kopiuj jako Nix";
    /// locked-row note (a Nix file, local.toml locked too)
    SET_IN_NIX_READONLY = "set in Nix · read-only here · y copy as Nix", "definido en Nix · solo lectura aquí · y copiar como Nix", "ustawione w Nix · tylko do odczytu tutaj · y kopiuj jako Nix";
    /// locked-row note (no Nix file, local.toml free)
    READONLY_WRITE = "read-only here · ⏎ or E writes local.toml", "solo lectura aquí · ⏎ o E escribe local.toml", "tylko do odczytu tutaj · ⏎ lub E zapisuje local.toml";
    /// locked-row note and cell line
    READ_ONLY_HERE = "read-only here", "solo lectura aquí", "tylko do odczytu tutaj";
    /// cell note of a Nix-linked host's key
    SET_IN_NIX_READONLY_HERE = "set in Nix · read-only here", "definido en Nix · solo lectura aquí", "ustawione w Nix · tylko do odczytu tutaj";
    /// cell note (hosts table); {0}: the key, {1}: the doc, {2}: the default, {3}: the apply word
    CELL_NOTE = "{0} · {1} · default {2} · apply: {3}", "{0} · {1} · por defecto {2} · aplicar: {3}", "{0} · {1} · domyślnie {2} · zastosuj: {3}";

    /// the panel group header's first word, and its narrow form
    PANEL_WORD = "panel", "tablero", "tablica";
    /// after "panel · panel.keys.*  ": the full panel group line
    PANEL_KEYS_FULL = "apply: open · dim = not built yet · vim keys in grey", "aplicar: abrir · atenuado = aún no disponible · teclas vim en gris", "zastosuj: otwórz · przygaszone = jeszcze niedostępne · klawisze vim na szaro";
    /// after "panel · panel.keys.*  ": the shorter panel group line
    PANEL_KEYS_DIM = "dim = not built yet", "atenuado = aún no disponible", "przygaszone = jeszcze niedostępne";

    /// token table head
    TOKEN_HEAD [same] = "token", "token", "token";
    /// token table head (the dark preset's name)
    DARK [same] = "dark", "dark", "dark";
    /// token table head (the light preset's name)
    LIGHT [same] = "light", "light", "light";
    /// token table head: what the token is for
    USED_FOR = "used for", "se usa para", "służy do";
    /// token table head (wide): the contrast of both presets
    CONTRAST_WIDE = "contrast dark · light", "contraste dark · light", "kontrast dark · light";
    /// token table head (narrow)
    CONTRAST = "contrast", "contraste", "kontrast";
    /// own-token line; {0}: the token, {1}: the value, {2}: the file, {3}: the ratio, {4}: the mark
    YOURS_WITH = "↳ {0} {1}  — {2} yours {3} {4}", "↳ {0} {1}  — {2} tuyo {3} {4}", "↳ {0} {1}  — {2} twoje {3} {4}";
    /// own-token line without a ratio; {0}: the token, {1}: the value, {2}: the file, {3}: the mark
    YOURS_PLAIN = "↳ {0} {1}  — {2} yours {3}", "↳ {0} {1}  — {2} tuyo {3}", "↳ {0} {1}  — {2} twoje {3}";
    /// token contrast figure; {0}, {1}: the two ratios
    ON_IT = "on it {0} · {1}", "sobre él {0} · {1}", "na nim {0} · {1}";
    /// token contrast (a single ground): measured on the ground only
    GROUND = "ground", "fondo", "tło";

    /// hosts table hint line (⏎, tab, +, D, X are keys)
    HOSTS_HINT = "⏎ edit a cell · tab cell · + add host · D doctor · X remove", "⏎ editar una celda · tab celda · + añadir equipo · D diagnóstico · X eliminar", "⏎ edytuj komórkę · tab komórka · + dodaj komputer · D diagnostyka · X usuń";

    /// add-flow steps line's prefix
    ADD_STEPS_START = "add host  1 name ", "añadir equipo  1 nombre ", "dodaj komputer  1 nazwa ";
    /// add-flow steps line (step 2)
    STEP_2_SSH [same] = " › 2 ssh ", " › 2 ssh ", " › 2 ssh ";
    /// add-flow steps line (step 3)
    STEP_3_DELIVER [same] = " › 3 deliver ", " › 3 deliver ", " › 3 deliver ";
    /// add-flow steps line (step 4)
    STEP_4_DOCTOR = " › 4 doctor", " › 4 diagnóstico", " › 4 diagnostyka";
    /// steps line when cut (step 1)
    STEP_1_NAME = "1 name ", "1 nombre ", "1 nazwa ";
    /// steps line when cut (step 2)
    STEP_2_SSH_CUT [same] = "2 ssh ", "2 ssh ", "2 ssh ";
    /// steps line when cut (step 3)
    STEP_3_DELIVER_CUT [same] = "3 deliver ", "3 deliver ", "3 deliver ";
    /// steps line suffix (step 2): the ssh names offered
    STEP_FROM_CONFIG = "   ssh from ~/.ssh/config", "   ssh desde ~/.ssh/config", "   ssh z ~/.ssh/config";
    /// add step 4 line (A applies, then D)
    STEP_4_LINE = "4 doctor: A apply, then D · on stays off until you turn it on", "4 diagnóstico: A aplicar, luego D · queda apagado hasta que lo actives", "4 diagnostyka: A zastosuj, potem D · pozostaje wyłączony, dopóki go nie włączysz";
    /// add step 2, no offers
    NO_OTHER_NAME = "no other name in ~/.ssh/config: type one", "no hay otro nombre en ~/.ssh/config: escribe uno", "brak innej nazwy w ~/.ssh/config: wpisz jedną";
    /// add step 2 label (the ssh names on offer)
    OFFERS = "offers", "sugerencias", "propozycje";

    /// keys-check block title (daneel keys check is the command)
    KEYS_CHECK_LIVE = "keys check  live · daneel keys check", "revisión de teclas  en vivo · daneel keys check", "sprawdzenie klawiszy  na żywo · daneel keys check";

    /// own-token source (the file word of a change not applied yet)
    PENDING = "pending", "pendiente", "oczekujący";
    /// pending column head; {0}: how many
    PENDING_COL_HEAD = "pending · {0}", "pendiente · {0}", "oczekujące · {0}";
    /// pending column: nothing waits
    NOTHING_PENDING = "nothing pending", "nada pendiente", "nic oczekującego";
    /// pending column note; {0}: the shared file
    IS_HOME_MANAGERS = "{0} is Home Manager's", "{0} es de Home Manager", "{0} należy do Home Manager";
    /// pending column footer (A and U are keys)
    PENDING_FOOT = "A apply  U revert all", "A aplicar  U revertir todo", "A zastosuj  U cofnij wszystko";
    /// pending column: a reload or restart key is among the changes
    APPLY_RELOADS = "apply reloads · snoozes end", "aplicar recarga · lo pospuesto termina", "zastosowanie przeładowuje · odłożenia się kończą";
    /// pending column (a reload waits)
    RELOAD_NOW = "R reload the service now", "R recargar el servicio ahora", "R przeładuj usługę teraz";
    /// pending column block: what a write is
    WRITES_ATOMIC = "writes are atomic, comments kept; a linked file is never written (exit 3)", "las escrituras son atómicas, los comentarios se conservan; un archivo enlazado nunca se escribe (exit 3)", "zapisy są atomowe, komentarze zachowane; plik podlinkowany nigdy nie jest zapisywany (exit 3)";
    /// pending column block (the keys section's export and import)
    EXPORT_IMPORT_BLOCK = "e export… P import…\nexport: the keys section, as TOML, to a file you name\nimport: a file's keys become pending changes, as a diff; checked like keys you press", "e exportar… P importar…\nexportar: la sección de teclas, como TOML, a un archivo que nombras\nimportar: las teclas de un archivo se convierten en cambios pendientes, como un diff; se comprueban como teclas que pulsas", "e eksportuj… P importuj…\neksport: sekcja klawiszy, jako TOML, do pliku, który nazwiesz\nimport: klawisze pliku stają się oczekującymi zmianami, jako diff; sprawdzane jak klawisze, które naciskasz";
    /// pending column block title (the hosts' alias)
    ALIAS [same] = "alias", "alias", "alias";
    /// pending column block: what the alias is
    ALIAS_BLOCK = "The alias is what a chip and a pill's host tag say (at most 12 columns).", "El alias es lo que dicen una ficha y la etiqueta de equipo de una píldora (como máximo 12 columnas).", "Alias to, co mówią czip i znacznik komputera pigułki (co najwyżej 12 kolumn).";
    /// pending column block title (the hosts' on, ssh and deliver columns)
    ON_SSH_DELIVER_TITLE = "on, ssh, deliver", "activado, ssh, deliver", "włączony, ssh, deliver";
    /// pending column block: off and streamed (the enabled and deliver values, kept as typed)
    ON_SSH_DELIVER_BLOCK = "Off: never asked, kept in the file; set in a machine's own table, it hides a host from that machine only. Streamed needs nothing installed but its panes cannot open in a tab, and its key may run anything.", "Off: nunca se pregunta, se conserva en el archivo; definido en la tabla de un equipo, oculta un equipo solo para ese equipo. Streamed no necesita nada instalado, pero sus paneles no pueden abrirse en una pestaña, y su tecla puede ejecutar cualquier cosa.", "Off: nigdy nie pytany, zachowany w pliku; ustawiony w tabeli komputera, ukrywa komputer tylko dla tego komputera. Streamed nie wymaga niczego zainstalowanego, ale jego panele nie mogą otwierać się w karcie, a jego klawisz może uruchomić cokolwiek.";
    /// pending column block title (+ is the key)
    ADD_HOST_TITLE = "add host", "añadir equipo", "dodaj komputer";
    /// pending column block: the add flow, step by step
    ADD_HOST_BLOCK = "Name, then ssh (offered from ~/.ssh/config, as init --detect), then deliver, then the doctor live. Nothing that grants access is automated: a key line is printed for a person to add.", "Nombre, luego ssh (ofrecido desde ~/.ssh/config, como init --detect), luego deliver, luego el diagnóstico en vivo. Nada que conceda acceso se automatiza: se imprime una línea de clave para que la añada una persona.", "Nazwa, potem ssh (proponowane z ~/.ssh/config, jak init --detect), potem deliver, potem diagnostyka na żywo. Nic, co przyznaje dostęp, nie jest automatyzowane: drukowana jest linia klucza, aby dodała ją osoba.";
    /// pending column block title (Home Manager writes the file)
    HOME_MANAGER_TITLE [same] = "home manager", "home manager", "home manager";
    /// pending column block: an edit of a host declared in Nix
    HOME_MANAGER_BLOCK = "With hosts declared in Nix, an edit here writes the same key to local.toml (override locally) or is copied as Nix.", "Con los equipos declarados en Nix, editar aquí escribe la misma clave en local.toml (sobrescribir en local) o se copia como Nix.", "Gdy komputery są zadeklarowane w Nix, edycja tutaj zapisuje ten sam klucz do local.toml (nadpisz lokalnie) lub jest kopiowana jako Nix.";

    /// hosts table column heads: the name, the alias, whether it is on, the ssh, the deliver, the wake, the colour, what it is now
    NAME = "name", "nombre", "nazwa";
    /// hosts table column head: the ssh it connects to
    SSH [same] = "ssh", "ssh", "ssh";
    /// hosts table column head: how the agent is delivered
    DELIVER [same] = "deliver", "deliver", "deliver";
    /// hosts table column head: the colour chip
    COLOUR = "colour", "color", "kolor";
    /// hosts table column head: what it is now (adding)
    NOW = "now", "ahora", "teraz";

    /// layers rail heading
    LAYERS_LAST_WINS = "layers, last wins", "capas, la última gana", "warstwy, ostatnia wygrywa";

    /// a host's table is pending removal: the value cell says so
    REMOVED = "(removed)", "(eliminado)", "(usunięty)";
    /// a key pending unset: the value cell says so
    DEFAULT_PAREN = "(default)", "(por defecto)", "(domyślne)";
    /// header, after the host count; {0}: how many are being added
    BEING_ADDED = " + {0} being added", " + {0} añadiéndose", " + {0} dodawanych";
    /// the text-edit prompt line (e)
    EXPORT_PROMPT = "export keys to (a file that is not there yet; ~/ is home): ", "exportar teclas a (un archivo que aún no existe; ~/ es el home): ", "eksportuj klawisze do (pliku, którego jeszcze nie ma; ~/ to home): ";
    /// the text-edit prompt line (P)
    IMPORT_PROMPT = "import keys from (a file; ~/ is home): ", "importar teclas de (un archivo; ~/ es el home): ", "importuj klawisze z (pliku; ~/ to home): ";

    /// footer hint (↑↓ moves between fields)
    HINT_FIELD = "↑↓ field", "↑↓ campo", "↑↓ pole";
    /// footer hint (←→ moves between sections)
    HINT_SECTION = "←→ section", "←→ sección", "←→ sekcja";
    /// footer hint (⏎ edits)
    HINT_EDIT = "⏎ edit", "⏎ editar", "⏎ edytuj";
    /// footer hint (space toggles)
    HINT_TOGGLE = "space toggle", "space alternar", "space przełącz";
    /// footer hint (/ searches every key)
    HINT_SEARCH = "/ search all keys", "/ buscar en todas las claves", "/ szukaj we wszystkich kluczach";
    /// footer hint (hosts table: waking a machine is not part of the design, README; colour is not built)
    HINT_WAKE_COLOUR = "wake: not planned, colour: not built yet";

    /// footer (esc closes)
    FOOT_ESC_CLOSE = "esc close", "esc cerrar", "esc zamknij";
    /// footer (⏎ goes, esc cancels)
    FOOT_GO = "⏎ go · esc cancels", "⏎ ir · esc cancela", "⏎ idź · esc anuluje";
    /// footer (add step 1)
    FOOT_NEXT = "⏎ next · esc cancel", "⏎ siguiente · esc cancelar", "⏎ dalej · esc anuluj";
    /// footer (add step 2)
    FOOT_SSH_NAMES = "↑↓ ssh names from ~/.ssh/config · ⏎ next · esc cancel", "↑↓ nombres ssh de ~/.ssh/config · ⏎ siguiente · esc cancelar", "↑↓ nazwy ssh z ~/.ssh/config · ⏎ dalej · esc anuluj";
    /// footer (add step 3)
    FOOT_DELIVER = "space or ↑↓ deliver · ⏎ add, off for now · joins off until the doctor passes · esc cancel", "space o ↑↓ deliver · ⏎ añadir, apagado por ahora · se une apagado hasta que pase el diagnóstico · esc cancelar", "space lub ↑↓ deliver · ⏎ dodaj, wyłączony na razie · dołącza wyłączony, dopóki diagnostyka nie przejdzie · esc anuluj";
    /// footer (add step 4)
    FOOT_DOCTOR_AGAIN = "A apply · D doctor again · joins off until the doctor passes · esc cancel", "A aplicar · D diagnóstico otra vez · se une apagado hasta que pase el diagnóstico · esc cancelar", "A zastosuj · D diagnostyka ponownie · dołącza wyłączony, dopóki diagnostyka nie przejdzie · esc anuluj";
    /// footer (capture, a key was pressed)
    FOOT_TAKE_IT = "⏎ take it  tab another  ⌫ none  esc keep", "⏎ tomarla  tab otra  ⌫ ninguna  esc conservar", "⏎ weź  tab inna  ⌫ brak  esc zachowaj";
    /// footer (capture, nothing pressed yet)
    FOOT_ANY_KEY = "any key is taken, esc and ⏎ too · ctrl-c cancels", "se captura cualquier tecla, también esc y ⏎ · ctrl-c cancela", "przechwytywany jest każdy klawisz, też esc i ⏎ · ctrl-c anuluje";
    /// footer (keys + a reload waits)
    FOOT_KEYS_RELOAD = "K keys check  e export  P import · R reload · A apply · U revert all · Z default · esc close", "K revisar teclas  e exportar  P importar · R recargar · A aplicar · U revertir todo · Z por defecto · esc cerrar", "K sprawdź klawisze  e eksportuj  P importuj · R przeładuj · A zastosuj · U cofnij wszystko · Z domyślne · esc zamknij";
    /// footer (keys)
    FOOT_KEYS = "K keys check  e export  P import · A apply · U revert all · u revert · Z default · esc close", "K revisar teclas  e exportar  P importar · A aplicar · U revertir todo · u revertir · Z por defecto · esc cerrar", "K sprawdź klawisze  e eksportuj  P importuj · A zastosuj · U cofnij wszystko · u cofnij · Z domyślne · esc zamknij";
    /// footer (a token is being edited)
    FOOT_COLOUR = "type a colour, #rrggbb · ⏎ take it · esc cancels", "escribe un color, #rrggbb · ⏎ tómalo · esc cancela", "wpisz kolor, #rrggbb · ⏎ weź · esc anuluje";
    /// footer (theme table)
    FOOT_THEME = "A apply · u revert · Z default · y copy as Nix · I explain", "A aplicar · u revertir · Z por defecto · y copiar como Nix · I explicar", "A zastosuj · u cofnij · Z domyślne · y kopiuj jako Nix · I wyjaśnij";
    /// footer (hosts)
    FOOT_HOSTS = "A apply · u revert field · + add host · D doctor · E override locally · esc back · close", "A aplicar · u revertir campo · + añadir equipo · D diagnóstico · E sobrescribir en local · esc volver · cerrar", "A zastosuj · u cofnij pole · + dodaj komputer · D diagnostyka · E nadpisz lokalnie · esc wstecz · zamknij";
    /// footer (hosts + a reload waits)
    FOOT_HOSTS_RELOAD = "R reload · A apply · u revert field · + add host · D doctor · E override locally · esc back · close", "R recargar · A aplicar · u revertir campo · + añadir equipo · D diagnóstico · E sobrescribir en local · esc volver · cerrar", "R przeładuj · A zastosuj · u cofnij pole · + dodaj komputer · D diagnostyka · E nadpisz lokalnie · esc wstecz · zamknij";
    /// footer (fields + a reload waits)
    FOOT_FIELDS_RELOAD = "R reload the service now · A apply · U revert all · u revert field · Z default · E override locally · y copy as Nix · esc close", "R recargar el servicio ahora · A aplicar · U revertir todo · u revertir campo · Z por defecto · E sobrescribir en local · y copiar como Nix · esc cerrar", "R przeładuj usługę teraz · A zastosuj · U cofnij wszystko · u cofnij pole · Z domyślne · E nadpisz lokalnie · y kopiuj jako Nix · esc zamknij";
    /// footer (fields)
    FOOT_FIELDS = "A apply · U revert all · u revert field · Z default · E override locally · y copy as Nix · I explain · esc close", "A aplicar · U revertir todo · u revertir campo · Z por defecto · E sobrescribir en local · y copiar como Nix · I explicar · esc cerrar", "A zastosuj · U cofnij wszystko · u cofnij pole · Z domyślne · E nadpisz lokalnie · y kopiuj jako Nix · I wyjaśnij · esc zamknij";

    /// search line label; {0}: what is typed and the cursor
    SEARCH_LABEL = "search: {0}", "buscar: {0}", "szukaj: {0}";

    /// broken-frame title
    BROKEN_TITLE = "daneel settings · the configuration does not load", "ajustes de daneel · la configuración no carga", "ustawienia daneel · konfiguracja się nie wczytuje";
    /// broken-frame note (daneel config validate is the command)
    BROKEN_NOTE = "… (daneel config validate shows all of it)", "… (daneel config validate lo muestra todo)", "… (daneel config validate pokazuje to wszystko)";
    /// broken-frame footer (R reads the files again)
    BROKEN_FOOT = "fix the file, then R reads it again · esc close", "arregla el archivo, luego R lo vuelve a leer · esc cerrar", "napraw plik, potem R przeczyta go ponownie · esc zamknij";

    /// said: the winning layer, after config.toml; {0}: the source
    HIDDEN_SETS_AFTER = "{0} sets it after config.toml: change it there, or E overrides it here", "{0} lo define después de config.toml: cámbialo allí, o E lo sobrescribe aquí", "{0} ustawia to po config.toml: zmień to tam albo E nadpisze to tutaj";
    /// said (add, a host in several files); {0}: the host
    HOST_IN_MANY_FILES = "{0} is set in more than one file: remove it in each with daneel config unset", "{0} está definido en más de un archivo: quítalo de cada uno con daneel config unset", "{0} jest ustawiony w więcej niż jednym pliku: usuń go w każdym przez daneel config unset";
    /// said (add, a host in config.d); {0}: the host
    HOST_IN_CONFIG_D = "{0} is set in config.d: change it there with daneel config set", "{0} está definido en config.d: cámbialo allí con daneel config set", "{0} jest ustawiony w config.d: zmień to tam przez daneel config set";
    /// said: this machine's own row; {0}: its name
    OWN_MACHINE = "{0} is this machine: on, ssh and deliver are built in; only the alias changes", "{0} es este equipo: activado, ssh y deliver están integrados; solo cambia el alias", "{0} to ten komputer: włączony, ssh i deliver są wbudowane; zmienia się tylko alias";
    /// said (remove); {0}: the host
    MARKED_REMOVAL = "{0} is marked for removal: u reverts it", "{0} está marcado para eliminar: u lo revierte", "{0} jest oznaczony do usunięcia: u to cofa";
    /// said: a row that is no key; {0}: the key
    NOT_A_KEY = "{0} is not a key: the hosts table changes it", "{0} no es una clave: la tabla de equipos la cambia", "{0} nie jest kluczem: zmienia go tabela komputerów";
    /// said: the change's file is read-only; {0}: the key or host, {1}: why
    READ_ONLY_HERE_WHY = "{0} is read-only here: {1}", "{0} es de solo lectura aquí: {1}", "{0} jest tutaj tylko do odczytu: {1}";
    /// said (a refused capture); {0}: the name, {1}: what was tried, {2}: the ✗ mark, {3}: why, {4}: what it keeps
    CAPTURE_REFUSED = "{0}: tried {1} · {2} {3} · refused, {4} kept", "{0}: se probó {1} · {2} {3} · rechazado, {4} se mantiene", "{0}: spróbowano {1} · {2} {3} · odrzucono, {4} zostaje";
    /// said (a taken key); {0}: the key, {1}: the other action
    ALSO_KEY_OF = "{0} is also the key of {1}", "{0} es también la tecla de {1}", "{0} jest też klawiszem {1}";
    /// said (D on a host not written yet); {0}: the host
    NOT_WRITTEN_APPLY = "{0} is not written yet: A apply, then D", "{0} aún no está escrito: A aplica y luego D", "{0} nie jest jeszcze zapisany: A zastosuj, potem D";
    /// said: a doctor is already running
    DOCTOR_RUNNING = "a doctor is running: esc drops it", "hay un diagnóstico en curso: esc lo descarta", "diagnostyka działa: esc ją przerywa";
    /// said, while the doctor runs; {0}: the host
    DOCTOR_OF = "doctor of {0}…", "diagnóstico de {0}…", "diagnostyka {0}…";
    /// said (U reverted everything)
    EVERY_CHANGE_REVERTED = "every change reverted", "todos los cambios revertidos", "wszystkie zmiany cofnięte";
    /// said (Z on the default); {0}: the key
    DEFAULT_ALREADY = "{0} is the default already", "{0} ya es el valor por defecto", "{0} jest już domyślne";
    /// said (Z on a key set elsewhere); {0}: the key, {1}: the file, {2}: the source
    NOT_SET_IN = "{0} is not set in {1}; {2} sets it", "{0} no está definido en {1}; {2} lo define", "{0} nie jest ustawiony w {1}; {2} to ustawia";
    /// said (y on a value that is empty); {0}: the key, {1}: "⏎ types one"
    NO_VALUE_TO_COPY = "{0} has no value to copy: {1}", "{0} no tiene valor que copiar: {1}", "{0} nie ma wartości do skopiowania: {1}";
    /// said (inside NO_VALUE_TO_COPY): ⏎ types the value
    TYPES_ONE = "⏎ types one", "⏎ escribe uno", "⏎ wpisuje jeden";
    /// said (I on a key set nowhere); {0}: the key
    SET_NOWHERE_DEFAULT = "{0}: set nowhere, the default", "{0}: no definido en ningún sitio, el valor por defecto", "{0}: nieustawione nigdzie, wartość domyślna";
    /// said (I): the word that joins the layers, winner first
    OVER = " over ", " sobre ", " nad ";
    /// said (A with nothing pending)
    NOTHING_TO_APPLY = "nothing to apply", "nada que aplicar", "nic do zastosowania";
    /// said (add step 1)
    HOST_NEEDS_NAME = "a host needs a name", "un equipo necesita un nombre", "komputer potrzebuje nazwy";
    /// said (add step 1)
    NAME_STARTS_LT = "a name cannot start with <", "un nombre no puede empezar por <", "nazwa nie może zaczynać się od <";
    /// said (add step 1)
    NAME_32_CHARS = "a name has at most 32 characters", "un nombre tiene como máximo 32 caracteres", "nazwa ma co najwyżej 32 znaki";
    /// said (add step 1)
    NAME_RULE = "a name is lower-case letters, digits and -, starting with a letter or a digit", "un nombre son letras minúsculas, dígitos y -, empezando por una letra o un dígito", "nazwa to małe litery, cyfry i -, zaczynająca się literą lub cyfrą";
    /// said (add step 1); {0}: the name
    HOST_ALREADY = "{0} is a host already", "{0} ya es un equipo", "{0} jest już komputerem";
    /// said (add, locked shared); {0}: the file Home Manager writes
    HM_WRITES = "Home Manager writes {0}: add the host there, programs.daneel.settings.hosts.NAME.ssh = \"ALIAS\";", "Home Manager escribe {0}: añade allí el equipo, programs.daneel.settings.hosts.NAME.ssh = \"ALIAS\";", "Home Manager zapisuje {0}: dodaj tam komputer, programs.daneel.settings.hosts.NAME.ssh = \"ALIAS\";";
    /// said (add, locked shared); {0}: the file the hosts go into
    HOSTS_GO_INTO = "hosts go into {0}, and that is not Daneel's to write here: add the host by hand", "los equipos van en {0}, y eso no lo escribe Daneel aquí: añade el equipo a mano", "komputery trafiają do {0}, a tego Daneel tu nie zapisuje: dodaj komputer ręcznie";
    /// said (add cancelled); {0}: the name
    ADDING_CANCELLED = "adding {0} cancelled", "añadir {0} cancelado", "dodawanie {0} anulowane";
    /// said (add step 2, empty ssh)
    SSH_NEEDS_NAME = "ssh needs a name: an alias of ~/.ssh/config or user@host", "ssh necesita un nombre: un alias de ~/.ssh/config o user@host", "ssh potrzebuje nazwy: alias z ~/.ssh/config lub user@host";
    /// said (remove of a host never written); {0}: the host
    NOT_WRITTEN_DROPPED = "{0} was not written: its pending changes are dropped", "{0} no se escribió: sus cambios pendientes se descartan", "{0} nie został zapisany: jego oczekujące zmiany są odrzucane";
    /// said (remove, already marked); {0}: the host
    MARKED_REMOVAL_ALREADY = "{0} is marked for removal already: u reverts it", "{0} ya está marcado para eliminar: u lo revierte", "{0} jest już oznaczony do usunięcia: u to cofa";
    /// said (remove of this machine); {0}: the name, {1}: the file, {2}: the shared-file tail
    REMOVE_SELF = "{0} is this machine: removes its table hosts.{0} from {1} (its alias and the rest it sets there); the machine stays{2}", "{0} es este equipo: quita su tabla hosts.{0} de {1} (su alias y lo demás que define allí); el equipo se queda{2}", "{0} to ten komputer: usuwa swoją tabelę hosts.{0} z {1} (jego alias i reszta, którą tam ustawia); komputer zostaje{2}";
    /// said (remove of this machine, shared file): the tail after REMOVE_SELF
    LOSE_HOST_SHARED = " here, and other machines that share that file lose this host", " aquí, y otros equipos que comparten ese archivo pierden este equipo", " tutaj, a inne komputery współdzielące ten plik tracą ten komputer";
    /// said (export); {0}: the path, {1}: the pending tail
    KEYS_WRITTEN_TO = "keys written to {0}{1}", "teclas escritas en {0}{1}", "klawisze zapisane do {0}{1}";
    /// said (export, with pending changes); the leading space is kept
    PENDING_NOT_IN = " (pending changes are not in it: A applies them)", " (los cambios pendientes no están en él: A los aplica)", " (oczekujące zmiany nie są w nim: A je stosuje)";
    /// said (apply); {0}: how many
    APPLIED_SHOWN = "applied {0}: shown the next time a popup opens", "aplicado {0}: se mostrará la próxima vez que se abra un popup", "zastosowano {0}: pokaże się przy następnym otwarciu okna";
    /// said (apply + a reload waits); {0}: how many
    APPLIED_RELOAD = "applied {0} · R reloads the service now (about 2 s)", "aplicado {0} · R recarga el servicio ahora (unos 2 s)", "zastosowano {0} · R przeładowuje usługę teraz (ok. 2 s)";
    /// the reload message's fallback word
    APPLIED = "applied", "aplicado", "zastosowano";
    /// the clash check (settings' capture, setup; daneel-client own.rs `clashes`): {0} the key, {1} the action, {2} the command tmux has there
    CLASH_TMUX = "prefix {0} ({1}) shadows tmux's own: {2}";
    /// the clash check: {0} the key, {1} the action, {2} the user's command there
    CLASH_YOURS = "prefix {0} ({1}) shadows yours: {2}";
    /// the clash check: {0} the key, {1} the action
    CLASH_PREFIX_KEY = "prefix {0} ({1}) is your prefix key too: pressing it twice no longer sends it";
    /// settings, after an Apply of keys.prefix.*: {0} what Apply said (`applied 1`)
    KEYS_BOUND = "{0}: bound in tmux at once";
    /// settings, after an Apply of keys.prefix.* that `daneel keys apply` did not bind: {0} what Apply said, {1} why
    KEYS_NOT_BOUND = "{0} · not bound in tmux: {1} · daneel keys apply";
    /// settings, after an Apply of keys.prefix.* where tmux runs without the bar: {0} what Apply said
    KEYS_NOT_LOADED = "{0} · the bar is not loaded in this tmux server: it binds them when it loads";
    /// settings, after an Apply of keys.prefix.* with no tmux server: {0} what Apply said
    KEYS_NO_SERVER = "{0} · no tmux server runs here: the bar binds them when it loads";
    /// settings, a row's apply word: keys.prefix.*, which `daneel keys apply` binds when Apply has written them
    APPLY_AT_ONCE = "at once";
    /// settings, a prefix key's capture: {0} ✓, {1} the key
    NO_OTHER_PREFIX = "{0} no other prefix action has {1}";
    /// settings, the footer while a prefix key waits for ⏎: one key, no list
    FOOT_TAKE_ONE = "⏎ take it  ⌫ none  esc keep";
    /// said (copy as Nix); {0}: the line
    COPIED = "copied: {0}", "copiado: {0}", "skopiowano: {0}";
    /// said (leaving, a doctor still runs); {0}: the hosts, joined
    WAITING_FOR_DOCTOR = "waiting for the doctor of {0} to close its connection…", "esperando al diagnóstico de {0} para cerrar su conexión…", "oczekiwanie na diagnostykę {0}, aby zamknęła połączenie…";
    /// said (a reload was asked while one runs)
    SERVICE_READS_AFTER = "the service reads it after the reload that runs", "el servicio lo leerá tras la recarga en curso", "usługa przeczyta to po trwającym przeładowaniu";
    /// said (a reload begins)
    RELOADING = "reloading the service… (about 2 s)", "recargando el servicio… (unos 2 s)", "przeładowywanie usługi… (ok. 2 s)";
    /// said (the reload finished)
    SERVICE_READ_AGAIN = "the service read the configuration again", "el servicio volvió a leer la configuración", "usługa ponownie przeczytała konfigurację";
    /// said (closing, waiting for the service)
    WAITING_FOR_SERVICE = "waiting for the service to read the configuration · esc leaves without it", "esperando a que el servicio lea la configuración · esc sale sin ella", "oczekiwanie, aż usługa przeczyta konfigurację · esc wychodzi bez tego";
    /// toast on the way out (daneel client reload is the command)
    LEFT_BEFORE_RELOAD = "left before the service was reloaded: daneel client reload if it keeps its old settings", "saliste antes de recargar el servicio: daneel client reload si conserva sus ajustes antiguos", "zamknięto przed przeładowaniem usługi: daneel client reload, jeśli zachowa stare ustawienia";
    /// reload error reason (daneel client reload is the command)
    DANEEL_NOT_FOUND = "this daneel cannot be found; run daneel client reload", "no se encuentra este daneel; ejecuta daneel client reload", "nie znaleziono tego daneel; uruchom daneel client reload";
    /// reload error reason (nothing else was said)
    IT_FAILED = "it failed", "falló", "nie powiodło się";
    /// reload error reason; {0}: the seconds waited
    NO_ANSWER_IN = "no answer in {0} s", "sin respuesta en {0} s", "brak odpowiedzi po {0} s";

    /// the doctor's summary, second part; {0}: how many are ok
    DOCTOR_OK [same] = "{0} ok", "{0} ok", "{0} ok";

    @plural HOSTS "settings: the hosts count, in the hosts table sub-lines" = ["{0} host", "{0} hosts"], ["{0} equipo", "{0} equipos"], ["{0} komputer", "{0} komputery", "{0} komputerów"];
    @plural SEARCH_ACT "settings: the search line while typing, by the match count" = ["{0} match · ⏎ or ↓ to act on them", "{0} matches · ⏎ or ↓ to act on them"], ["{0} coincidencia · ⏎ o ↓ para actuar sobre ellas", "{0} coincidencias · ⏎ o ↓ para actuar sobre ellas"], ["{0} trafienie · ⏎ lub ↓, by na nich działać", "{0} trafienia · ⏎ lub ↓, by na nich działać", "{0} trafień · ⏎ lub ↓, by na nich działać"];
    @plural SEARCH_END "settings: the search line once ⏎ or ↓ ended the typing, by the match count" = ["{0} match · esc ends the search here", "{0} matches · esc ends the search here"], ["{0} coincidencia · esc termina la búsqueda aquí", "{0} coincidencias · esc termina la búsqueda aquí"], ["{0} trafienie · esc kończy tu wyszukiwanie", "{0} trafienia · esc kończy tu wyszukiwanie", "{0} trafień · esc kończy tu wyszukiwanie"];
    @plural INCLUDED_NOT_READ "settings, add step 2: ssh Include files not read, by the count" = ["{0} included file not read", "{0} included files not read"], ["{0} archivo incluido sin leer", "{0} archivos incluidos sin leer"], ["{0} dołączony plik nieodczytany", "{0} dołączone pliki nieodczytane", "{0} dołączonych plików nieodczytanych"];
    @plural APPLY_WAITS_WRONG "settings: Apply waits while fields are wrong, by the count" = ["apply waits: {0} field is wrong", "apply waits: {0} fields are wrong"], ["aplicar espera: {0} campo incorrecto", "aplicar espera: {0} campos incorrectos"], ["zastosowanie czeka: {0} pole jest błędne", "zastosowanie czeka: {0} pola są błędne", "zastosowanie czeka: {0} pól jest błędnych"];
    @plural CAPTURE_LEFT "settings, capture: actions left with no key, by the count of the names" = ["  {0} is left with no key", "  {0} are left with no key"], ["  {0} se queda sin tecla", "  {0} se quedan sin tecla"], ["  {0} zostaje bez klawisza", "  {0} zostają bez klawisza", "  {0} zostaje bez klawisza"];
    @plural REMOVAL_DROPPED "settings, remove: pending changes dropped, by the count" = ["{0} pending change of {1} dropped: the removal replaces it", "{0} pending changes of {1} dropped: the removal replaces them"], ["{0} cambio pendiente de {1} descartado: la eliminación lo reemplaza", "{0} cambios pendientes de {1} descartados: la eliminación los reemplaza"], ["{0} oczekująca zmiana {1} odrzucona: usunięcie ją zastępuje", "{0} oczekujące zmiany {1} odrzucone: usunięcie je zastępuje", "{0} oczekujących zmian {1} odrzuconych: usunięcie je zastępuje"];
    @plural IMPORTED "settings, import: keys imported, by the count" = ["imported {0} key", "imported {0} keys"], ["importada {0} tecla", "importadas {0} teclas"], ["zaimportowano {0} klawisz", "zaimportowano {0} klawisze", "zaimportowano {0} klawiszy"];
    @plural OTHER_ACTION_LOSE "settings, import: other actions that lose a key, by the count" = [" · {0} other action loses a key", " · {0} other actions lose a key"], [" · {0} otra acción pierde una tecla", " · {0} otras acciones pierden una tecla"], [" · {0} inna akcja traci klawisz", " · {0} inne akcje tracą klawisz", " · {0} innych akcji traci klawisz"];
    @plural OTHER_SETTING_LEFT "settings, import: other settings left out, by the count" = [" · {0} other setting left out (config import takes those)", " · {0} other settings left out (config import takes those)"], [" · {0} otro ajuste omitido (config import los toma)", " · {0} otros ajustes omitidos (config import los toma)"], [" · {0} inne ustawienie pominięte (config import je bierze)", " · {0} inne ustawienia pominięte (config import je bierze)", " · {0} innych ustawień pominiętych (config import je bierze)"];
    @plural WRONG "settings, the header: fields that are wrong; {0}: a glyph, {1}: how many" = ["{0}{1} wrong", "{0}{1} wrong"], ["{0}{1} incorrecto", "{0}{1} incorrectos"], ["{0}{1} błędne", "{0}{1} błędne", "{0}{1} błędnych"];
    @plural HEADER_PENDING "settings, the header: pending changes; {0}: how many" = ["●{0} pending", "●{0} pending"], ["●{0} pendiente", "●{0} pendientes"], ["●{0} oczekująca", "●{0} oczekujące", "●{0} oczekujących"];
    @plural HOSTS_ABOVE "settings, the hosts table cut: hosts above what is shown, by the count" = ["↑ {0} host above", "↑ {0} hosts above"], ["↑ {0} equipo arriba", "↑ {0} equipos arriba"], ["↑ {0} komputer wyżej", "↑ {0} komputery wyżej", "↑ {0} komputerów wyżej"];
    @plural MORE_HOSTS "settings, the hosts table cut: hosts below what is shown, by the count" = ["↓ {0} more host", "↓ {0} more hosts"], ["↓ {0} equipo más", "↓ {0} equipos más"], ["↓ {0} komputer więcej", "↓ {0} komputery więcej", "↓ {0} komputerów więcej"];
    @plural N_FIELDS "settings, after a section's name: its fields, by the count" = ["{0} field", "{0} fields"], ["{0} campo", "{0} campos"], ["{0} pole", "{0} pola", "{0} pól"];
    @plural PENDING_NOT_APPLIED "settings, esc with pending changes, by the count" = ["{0} pending, not applied: esc again leaves it, A applies it", "{0} pending, not applied: esc again leaves them, A applies"], ["{0} pendiente, sin aplicar: esc otra vez lo deja, A lo aplica", "{0} pendientes, sin aplicar: esc otra vez los deja, A aplica"], ["{0} oczekująca, niezastosowana: esc ponownie ją zostawia, A ją stosuje", "{0} oczekujące, niezastosowane: esc ponownie je zostawia, A stosuje", "{0} oczekujących, niezastosowanych: esc ponownie je zostawia, A stosuje"];
    @plural DOCTOR_OPTIONAL "settings, the doctor's summary, last part: optional checks (a check: sprawdzenie, neuter)" = ["{0} optional", "{0} optional"], ["{0} opcional", "{0} opcionales"], ["{0} opcjonalne", "{0} opcjonalne", "{0} opcjonalnych"];
    @plural DOCTOR_CHECKS "settings, the doctor's summary, first part: checks run" = ["{0} check", "{0} checks"], ["{0} comprobación", "{0} comprobaciones"], ["{0} sprawdzenie", "{0} sprawdzenia", "{0} sprawdzeń"];
    @plural DOCTOR_NEED "settings, the doctor's summary, third part: checks that need a person" = ["{0} needs a person", "{0} need a person"], ["{0} necesita a una persona", "{0} necesitan a una persona"], ["{0} wymaga człowieka", "{0} wymagają człowieka", "{0} wymaga człowieka"];
}
