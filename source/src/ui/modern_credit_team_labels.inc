/* Native interface catalogue: translatable labels, never personal names. */
static const char* credit_team_label(CreditLabel label,bool localized)
{
    switch(label) {
    case CL_UNOFFICIAL: return localized?tr("Un projet communautaire non officiel","An unofficial community project"):"An unofficial community project";
    case CL_FAITHFUL: return localized?tr("Arcanum fidèle, pour les systèmes modernes, avec améliorations facultatives","Faithful Arcanum for modern systems, with optional enhancements"):"Faithful Arcanum for modern systems, with optional enhancements";
    case CL_PROJECT: return localized?tr("Projet","Project"):"Project";
    case CL_MAINTAINER: return localized?tr("Responsable du projet","Project maintainer"):"Project maintainer";
    case CL_CONTRIBUTOR: return localized?tr("Contributeur","Contributor"):"Contributor";
    case CL_FOUNDATIONS: return localized?tr("Fondements communautaires","Community foundations"):"Community foundations";
    case CL_AND_CONTRIBUTORS: return localized?tr("et contributeurs","and contributors"):"and contributors";
    case CL_CONTRIBUTORS: return localized?tr("Contributeurs et tests","Project contributors & testing"):"Project contributors & testing";
    case CL_LOCALIZATION: return localized?tr("Localisation","Localization"):"Localization";
    case CL_ES: return localized?tr("Espagnol","Spanish"):"Spanish";
    case CL_FR: return localized?tr("Français","French"):"French";
    case CL_DE: return localized?tr("Allemand","German"):"German";
    case CL_IT: return localized?tr("Italien","Italian"):"Italian";
    case CL_RU: return localized?tr("Russe","Russian"):"Russian";
    case CL_UK: return localized?tr("Ukrainien","Ukrainian"):"Ukrainian";
    case CL_PL: return localized?tr("Polonais","Polish"):"Polish";
    case CL_CZ: return localized?tr("Tchèque","Czech"):"Czech";
    case CL_ORIGINAL: return localized?tr("Original","Original"):"Original";
    case CL_OFFICIAL_TEAM: return localized?tr("Équipe de localisation officielle","Official localization team"):"Official localization team";
    case CL_OFFICIAL_VOICE: return localized?tr("Équipes de localisation et de doublage officielles","Official localization and voice teams"):"Official localization and voice teams";
    case CL_OFFICIAL: return localized?tr("Édition officielle","Official edition"):"Official edition";
    case CL_UAP_ADAPT: return localized?tr("Adaptation UAP","UAP adaptation"):"UAP adaptation";
    case CL_RENAISSANCE: return localized?tr("Adaptation Renaissance","Renaissance adaptation"):"Renaissance adaptation";
    case CL_DONOR: return localized?tr("Pack source","Donor pack"):"Donor pack";
    case CL_PARTICIPANT: return localized?tr("Participant","Participant"):"Participant";
    case CL_AND_TEAM: return localized?tr("et son équipe","and team"):"and team";
    case CL_ORIGINAL_ARCANUM: return localized?tr("Arcanum original","Original Arcanum"):"Original Arcanum";
    case CL_OTHER: return localized?tr("Et les autres contributeurs au projet","And other project contributors"):"And other project contributors";
    case CL_JA: return localized?tr("Japonais","Japanese"):"Japanese";
    case CL_IN_PREPARATION: return localized?tr("(en préparation)","(in preparation)"):"(in preparation)";
    case CL_NONE: return "";
    }
    return "";
}
