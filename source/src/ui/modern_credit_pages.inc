/* The module specifies the slide order. Only headings and roles are translated. */
static bool credit_original_text(int slide, bool localized, SDL_FRect panel, CreditLayout* layout)
{
    switch(slide) {
    case 45: {
        const CreditTextRow rows[]={
            {"Jason D. Anderson",1},
            {"Leonard Boyarsky",1},
            {"Tim Cain",1},
            {"David Bragg",1},
            {"Mark Harrison",1},
            {"Chris Jones",1},
            {"Michael McCarthy",1},
            {"Chad Moore",1},
            {"Steve Moret",1},
            {"Yong Park",1},
            {"Jesse Reynolds",1},
            {"Sharon Shellman",1},
        };
        const CreditTextPage page={sizeof(rows)/sizeof(rows[0]),rows,UINT64_C(0x8)};
        return credit_prepare_native_text(&page,panel,layout);
    }
    case 46: {
        const CreditTextRow rows[]={
            {localized ? tr("Tests et conception en interne","In-House Testing and Design") : "In-House Testing and Design",2},
            {"Sissie Chang",1},
            {"Tiffany Chu",1},
            {"Scott Jacobson",1},
            {"Cynthia Komm",1},
            {localized ? tr("Animations supplémentaires des monstres","Additional Monster Animations") : "Additional Monster Animations",2},
            {"Dominick Cecere",1},
            {localized ? tr("Modélisation et textures additionnelles des personnages","Additional Character Modeling and Texturing") : "Additional Character Modeling and Texturing",2},
            {"Michael Dean",1},
            {localized ? tr("Programmation sonore","Sound Programming") : "Sound Programming",2},
            {"Kurt Dekker",1},
            {localized ? tr("Dialogues générés","Generated Dialog") : "Generated Dialog",2},
            {"Edward R. G. Mortimer",1},
        };
        const CreditTextPage page={sizeof(rows)/sizeof(rows[0]),rows,UINT64_C(0xaa0)};
        return credit_prepare_native_text(&page,panel,layout);
    }
    case 47: {
        const CreditTextRow rows[]={
            {localized ? tr("Cinématiques supplémentaires","Additional Cinematics") : "Additional Cinematics",3},
            {"Blur Studios",3},
            {localized ? tr("Supervision des images de synthèse","CG Supervisor") : "CG Supervisor",2},
            {"Jeremy Cook",1},
            {localized ? tr("Production","Producer") : "Producer",2},
            {"Al Shier",1},
            {localized ? tr("Équipe d'animation","Animation Team") : "Animation Team",2},
            {"Asier Lavina Hernaez",1},
            {"Noel McGinn",1},
            {"Paul Taylor",1},
            {"Bill Zahn",1},
            {"Computer Café",3},
            {localized ? tr("Équipe d'animation","Animation Team") : "Animation Team",2},
            {"Jeff Goldman",1},
            {"Domenic DiGiorgio",1},
            {"David Ebner",1},
            {"Akira Orikasa",1},
            {"Mike Bozulich",1},
            {"Taron Baysal",1},
            {"Steve Arguello",1},
            {"Brandon Davis",1},
            {"Trevor Harder",1},
            {"Shannon Wegner",1},
            {"Vicki Weimer",1},
        };
        const CreditTextPage page={sizeof(rows)/sizeof(rows[0]),rows,UINT64_C(0x802)};
        return credit_prepare_native_text(&page,panel,layout);
    }
    case 48: {
        const CreditTextRow rows[]={
            {localized ? tr("Vice-présidence principale","Senior Vice President") : "Senior Vice President",2},
            {"J. Mark Hood",1},
            {localized ? tr("Développement","Development") : "Development",3},
            {localized ? tr("Production exécutive","Executive Producer") : "Executive Producer",2},
            {"Mark Seibert",1},
            {localized ? tr("Responsables de production","Sr. Producers") : "Sr. Producers",2},
            {"Don Wilkins",1},
            {"Jeff Pobst",1},
            {localized ? tr("Assistance de production","Assistant Producer") : "Assistant Producer",2},
            {"Bernadette Pryor",1},
            {localized ? tr("Marketing","Marketing") : "Marketing",3},
            {localized ? tr("Vice-présidence du marketing","Vice President Marketing") : "Vice President Marketing",2},
            {"Jim Veevaert",1},
            {localized ? tr("Direction du marketing","Director of Marketing") : "Director of Marketing",2},
            {"Koren Buckner",1},
            {localized ? tr("Chef de produit","Product Manager") : "Product Manager",2},
            {"Charles Holtzclaw",1},
            {localized ? tr("Production marketing","Marketing Producer") : "Marketing Producer",2},
            {"Glenn Oliver",1},
        };
        const CreditTextPage page={sizeof(rows)/sizeof(rows[0]),rows,UINT64_C(0x404)};
        return credit_prepare_native_text(&page,panel,layout);
    }
    case 49: {
        const CreditTextRow rows[]={
            {localized ? tr("Rédaction web","Web Editor") : "Web Editor",2},
            {"Guy Welch",1},
            {localized ? tr("Responsable de l'information marketing","Marketing Info. Manager") : "Marketing Info. Manager",2},
            {"Ingrid Pelzer",1},
            {localized ? tr("Assistance à l'information marketing","Marketing Info. Assistant") : "Marketing Info. Assistant",2},
            {"Jelaine Kraetsch",1},
            {localized ? tr("Responsable de marque pour l'Europe","European Brand Manager") : "European Brand Manager",2},
            {"Michael Fuller",1},
            {localized ? tr("Relations publiques","Public Relations") : "Public Relations",3},
            {localized ? tr("Responsable des relations publiques","Public Relations Manager") : "Public Relations Manager",2},
            {"Adam Kahn",1},
            {localized ? tr("Coordination des relations publiques","Public Relations Coordinator") : "Public Relations Coordinator",2},
            {"Kellie Hobin",1},
            {localized ? tr("Services créatifs","Creative Services") : "Creative Services",2},
            {"Orlena Yeung",1},
            {localized ? tr("Conception graphique du manuel","Manual Graphic Design") : "Manual Graphic Design",2},
            {"Arthur Hagman",1},
            {localized ? tr("Conception de l'emballage","Package Design") : "Package Design",2},
            {"Azyenberg Group",1},
        };
        const CreditTextPage page={sizeof(rows)/sizeof(rows[0]),rows,UINT64_C(0x100)};
        return credit_prepare_native_text(&page,panel,layout);
    }
    case 50: {
        const CreditTextRow rows[]={
            {localized ? tr("Composition et enregistrement de la musique","Music Composition and Recording") : "Music Composition and Recording",2},
            {"Ben Houge",1},
            {localized ? tr("Production graphique","Art Production") : "Art Production",2},
            {"Ray Bornstein",1},
            {localized ? tr("Graphisme et animation","Art and Animation") : "Art and Animation",2},
            {"Jason Robertson",1},
            {localized ? tr("Enregistrement des dialogues","Dialogue Recording") : "Dialogue Recording",3},
            {localized ? tr("Direction artistique et distribution des voix","Voice Directing & Casting") : "Voice Directing & Casting",2},
            {"Jeff Pobst",1},
            {"Leonard Boyarsky",1},
            {"Chad Moore",1},
            {localized ? tr("Spécialiste de l'enregistrement des voix","Voice Recording Specialist") : "Voice Recording Specialist",2},
            {"Mike Caviezal",1},
            {localized ? tr("Enregistrement des voix chez","Voices Recorded at") : "Voices Recorded at",2},
            {"Waves Sound Recorders, LA CA.",1},
            {localized ? tr("Ingénieur du son pour les voix","Voice Recording Engineer") : "Voice Recording Engineer",2},
            {"Michael Klinger",1},
            {localized ? tr("Agence de casting voix","Voice Casting Services") : "Voice Casting Services",2},
            {"The Voicecaster, Burbank CA",1},
            {localized ? tr("Direction du casting voix","Voice Casting Directors") : "Voice Casting Directors",2},
            {"Huck Liggett",1},
            {"Martha Mayakis",1},
            {"LeAnne Koehnen",1},
        };
        const CreditTextPage page={sizeof(rows)/sizeof(rows[0]),rows,UINT64_C(0x40)};
        return credit_prepare_native_text(&page,panel,layout);
    }
    case 51: {
        const CreditTextRow rows[]={
            {localized ? tr("Gestion des cachets","Talent Paymaster") : "Talent Paymaster",2},
            {"The Talent Fund, Half-Moon Bay, CA.",1},
            {localized ? tr("Effets sonores","Sound Effects") : "Sound Effects",2},
            {"Ben Houge",1},
            {localized ? tr("Postproduction","Post Processing") : "Post Processing",2},
            {"Ben Houge",1},
            {"Mike Caviezal",1},
            {localized ? tr("Ingénierie du son","Audio Engineering") : "Audio Engineering",2},
            {"Evan Buehler",1},
            {localized ? tr("Distribution des voix","Cast of Characters") : "Cast of Characters",3},
            {"Virgil",2},
            {"Rino Romano",1},
            {"Raven",2},
            {"Tasia Valenza",1},
            {"Simeon Tor",2},
            {"Dwight Schultz",1},
            {"Silver Lady",2},
            {"Diane Pershing",1},
            {localized ? tr("Kan Hua, narrateur","Kan Hua, Narrator") : "Kan Hua, Narrator",2},
            {"Kay Kuter",1},
            {"Z'an Al'urin",2},
            {"Phillese Sampler",1},
        };
        const CreditTextPage page={sizeof(rows)/sizeof(rows[0]),rows,UINT64_C(0x200)};
        return credit_prepare_native_text(&page,panel,layout);
    }
    case 52: {
        const CreditTextRow rows[]={
            {"Loghaire",2},
            {"Barry Dennen",1},
            {"Kerghan",2},
            {"Jeff Coopwood",1},
            {"Gilbert Bates",2},
            {"Nick Jameson",1},
            {"Magnus",2},
            {"Julian West",1},
            {"Arronax, Gar, Joachim, Nasrudin",2},
            {"Jim Ward",1},
            {"Franklin",2},
            {"Michael Gough",1},
            {"Torian",2},
            {"Mark Klastorin",1},
            {"M'in Gorad",2},
            {"Gisselle Loren",1},
            {"Geoffrey",2},
            {"Richard Tatum",1},
            {localized ? tr("Assurance qualité","Quality Assurance") : "Quality Assurance",3},
            {localized ? tr("Direction de l'assurance qualité","QA Director") : "QA Director",2},
            {"Gary Stevens",1},
        };
        const CreditTextPage page={sizeof(rows)/sizeof(rows[0]),rows,UINT64_C(0x40000)};
        return credit_prepare_native_text(&page,panel,layout);
    }
    case 53: {
        const CreditTextRow rows[]={
            {localized ? tr("Supervision des tests","QA Supervisor") : "QA Supervisor",2},
            {"Ken Eaton",1},
            {localized ? tr("Responsables des tests","QA Leads") : "QA Leads",2},
            {"Chad Martin",1},
            {"Chris Mason",1},
            {localized ? tr("Équipe de test","QA Testers") : "QA Testers",2},
            {"Aaron Contreras",1},
            {"Joe Easter",1},
            {"Sonya Faugno",1},
            {"Danny Harrison",1},
            {"Zach Hays",1},
            {"Dave Jordan",1},
            {"Rich Nelson",1},
            {"Quang Pham",1},
            {"Jon Pulling",1},
            {"Niko Simonson",1},
            {"Lester Stocker",1},
            {"Brian Wilkinson",1},
            {localized ? tr("Compatibilité matérielle","Hardware Compatibility") : "Hardware Compatibility",3},
            {localized ? tr("Responsable du laboratoire de compatibilité","Compatibility Lab Manager") : "Compatibility Lab Manager",2},
            {"Pat Callahan",1},
            {localized ? tr("Technicien du laboratoire de compatibilité","Compatibility Lab Tech.") : "Compatibility Lab Tech.",2},
            {"Sean Meichle",1},
            {"Mark Storie",1},
        };
        const CreditTextPage page={sizeof(rows)/sizeof(rows[0]),rows,UINT64_C(0x40000)};
        return credit_prepare_native_text(&page,panel,layout);
    }
    case 54: {
        const CreditTextRow rows[]={
            {localized ? tr("Équipe d'assistance","Support Staff") : "Support Staff",3},
            {localized ? tr("Certification des produits","Corp. Product Certification") : "Corp. Product Certification",2},
            {"Chris Slack",1},
            {"Matthew Kangas",1},
            {localized ? tr("Responsable de l'assistance technique","Tech. Support Manager") : "Tech. Support Manager",2},
            {"Brian Moss",1},
            {"Sierra.com",3},
            {localized ? tr("Production de Titan","Titan Producers") : "Titan Producers",2},
            {"Ross Perez",1},
            {"Ron Daniels",1},
            {localized ? tr("Ingénieur principal de Titan","Titan Lead Engineer") : "Titan Lead Engineer",2},
            {"Erik De Bonte",1},
            {localized ? tr("Ingénieurs de Titan","Titan Engineers") : "Titan Engineers",2},
            {"Mike Nicolino",1},
            {"Lee Olds",1},
            {"Noel Wade",1},
            {"Brian Rothstein",1},
            {"Len Skiena",1},
            {"Dean Webster",1},
            {localized ? tr("Responsable des tests de Titan","Titan QA Lead Tester") : "Titan QA Lead Tester",2},
            {"Eric Harman",1},
            {localized ? tr("Test de Titan","Titan QA Tester") : "Titan QA Tester",2},
            {"David Cain",1},
        };
        const CreditTextPage page={sizeof(rows)/sizeof(rows[0]),rows,UINT64_C(0x40)};
        return credit_prepare_native_text(&page,panel,layout);
    }
    case 55: {
        const CreditTextRow rows[]={
            {localized ? tr("Production internationale","ROW Producer") : "ROW Producer",2},
            {"Warren Wright",1},
            {localized ? tr("Remerciements particuliers","Special Thanks") : "Special Thanks",3},
            {"Hubert Joly",1},
            {"Dave Grenewetzki",1},
            {"Phillip O'Niel",1},
            {"Ralph Giuffre",1},
            {"Suki Havre",1},
            {"Brad Nelson",1},
            {"Eric Roeder",1},
            {"Nancy Rinchardt",1},
            {"Ron Crawford",1},
            {"Kelly Zmak",1},
            {"Flavie Gufflet",1},
            {"Mark Iverson",1},
            {"Christine Smith",1},
            {"Patricia Rice",1},
            {"Beth Freeman",1},
            {"Angie Raymundo",1},
            {"Arcanum Beta Testers",1},
        };
        const CreditTextPage page={sizeof(rows)/sizeof(rows[0]),rows,UINT64_C(0x4)};
        return credit_prepare_native_text(&page,panel,layout);
    }
    default: return false;
    }
}
