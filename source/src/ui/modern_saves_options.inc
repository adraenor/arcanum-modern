/* Options > Saves: how many saves each rotation keeps, and what they cost. */
static ModernSaveUsage saves_usage;

/* A note on the whole width below a setting; returns the next row. */
static float saves_note(float x, float y, float w, const char* text)
{
    button_label(0, text, (SDL_FRect) { x, y + MENU_ROW + 2, w, 30 }, false, MUTED);
    return y + MENU_ROW + 38;
}

static void draw_saves_options(float x, float y, float w)
{
    char value[64], text[256];
    int quick = modern_saves_kept(MODERN_QUICK_SAVES_KEY);
    int periodic = modern_saves_kept(MODERN_PERIODIC_SAVES_KEY);
    int minutes = modern_periodic_minutes();

    option_section(x, y, w, tr("Sauvegardes", "Saves"));
    y += MENU_ROW + 8;

    snprintf(value, sizeof(value), "%d", quick);
    option_choice(x, y, w, tr("Rapides conservées", "Quick saves kept"), value,
        QUICK_SAVES_ACTION, QUICK_SAVES_ACTION + 1,
        quick > MODERN_SAVES_KEPT_MIN, quick < MODERN_SAVES_KEPT_MAX, true);
    y = saves_note(x, y, w, tr("Chaque sauvegarde rapide est distincte ; la plus ancienne est supprimée au-delà de ce nombre.",
        "Each quick save is separate; beyond this number the oldest is deleted."));

    if (minutes) snprintf(value, sizeof(value), tr("Toutes les %d min", "Every %d min"), minutes);
    else snprintf(value, sizeof(value), "%s", tr("Désactivé", "Off"));
    option_choice(x, y, w, tr("Sauvegarde périodique", "Periodic save"), value,
        PERIODIC_MINUTES_ACTION, PERIODIC_MINUTES_ACTION + 1,
        modern_periodic_minutes_step(minutes, -1) != minutes,
        modern_periodic_minutes_step(minutes, 1) != minutes, true);
    y = saves_note(x, y, w, tr("Temps de jeu effectif. Attend la fin des combats et des dialogues.",
        "Counts time played. Waits until combat and dialogue are over."));

    snprintf(value, sizeof(value), "%d", periodic);
    option_choice(x, y, w, tr("Périodiques conservées", "Periodic saves kept"), value,
        PERIODIC_SAVES_ACTION, PERIODIC_SAVES_ACTION + 1,
        minutes && periodic > MODERN_SAVES_KEPT_MIN, minutes && periodic < MODERN_SAVES_KEPT_MAX, minutes != 0);
    snprintf(text, sizeof(text), tr("Permet de revenir environ %d minutes en arrière.",
        "Lets you go back about %d minutes."), minutes * periodic);
    y = saves_note(x, y, w, minutes ? text : "");

    option_row(x, y, w, tr("Sauvegardes automatiques", "Automatic saves"), true);
    option_button(option_control(x, y, w, MENU_VALUE), 447, option_yes_no(settings_get_value(&settings, MODERN_AUTOSAVE_KEY) != 0), false, true);
    y = saves_note(x, y, w, tr("Avant et après les combats, et avant les changements de zone.",
        "Before and after combat, and before changing areas."));

    option_row(x, y, w, tr("Sauvegardes d’arrivée", "Arrival saves"), true);
    option_button(option_control(x, y, w, MENU_VALUE), ARRIVAL_SAVES_ACTION, option_yes_no(settings_get_value(&settings, MODERN_ARRIVAL_SAVES_KEY) != 0), false, true);
    y = saves_note(x, y, w, tr("Dans chaque lieu, garde votre premier et votre dernier passage.",
        "Keeps your first and latest arrival in each place."));

    option_row(x, y, w, tr("Dossier des sauvegardes", "Save directory"), true);
    option_button(option_control(x, y, w, MENU_VALUE), 448, tr("Modifier…", "Change…"), false, !tig_net_is_active());
    const double megabyte = 1024.0 * 1024.0;
    int used = snprintf(text, sizeof(text), "%s  ·  ", *modern_save_directory_get() ? tr("Personnalisé", "Custom") : tr("Dossier du jeu", "Game folder"));
    snprintf(text + used, sizeof(text) - used, tr("%u sauvegardes : %.1f Mo au total ; la plus grande fait %.1f Mo.",
        "%u saves: %.1f MB in total; the largest is %.1f MB."),
        saves_usage.saves, saves_usage.bytes / megabyte, saves_usage.largest / megabyte);
    saves_note(x, y, w, text);
}

static bool saves_options_action(int action)
{
    if (action == SAVES_TAB_ACTION) {
        if (!modern_graphics.deadline) {
            options_tab = OPTIONS_SAVES_TAB;
            key_edit = -1;
            modern_save_usage(&saves_usage);
        }
        return true;
    }
    if (options_tab != OPTIONS_SAVES_TAB) return false;

    int step = action & 1 ? 1 : -1;
    switch (action) {
    case 447:
        settings_set_value(&settings, MODERN_AUTOSAVE_KEY, !settings_get_value(&settings, MODERN_AUTOSAVE_KEY));
        break;
    case ARRIVAL_SAVES_ACTION:
        settings_set_value(&settings, MODERN_ARRIVAL_SAVES_KEY, !settings_get_value(&settings, MODERN_ARRIVAL_SAVES_KEY));
        break;
    case QUICK_SAVES_ACTION:
    case QUICK_SAVES_ACTION + 1:
    case PERIODIC_SAVES_ACTION:
    case PERIODIC_SAVES_ACTION + 1: {
        const char* key = action < PERIODIC_SAVES_ACTION ? MODERN_QUICK_SAVES_KEY : MODERN_PERIODIC_SAVES_KEY;
        settings_set_value(&settings, key,
            SDL_clamp(modern_saves_kept(key) + step, MODERN_SAVES_KEPT_MIN, MODERN_SAVES_KEPT_MAX));
        break;
    }
    case PERIODIC_MINUTES_ACTION:
    case PERIODIC_MINUTES_ACTION + 1:
        settings_set_value(&settings, MODERN_PERIODIC_MINUTES_KEY,
            modern_periodic_minutes_step(modern_periodic_minutes(), step));
        break;
    default:
        return false;
    }
    settings_save(&settings);
    return true;
}
