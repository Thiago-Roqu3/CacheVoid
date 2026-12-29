use Category::*;
use Product::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(in crate::ui) enum Product {
    #[default]
    Brave,
    Discord,
    Spotify,
    Edge,
    Teams,
    OneDrive,
    Office,
    Code,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Category {
    #[default]
    All,
    Speed,
    Privacy,
    Visual,
}

type Text = [&'static str; 3];
fn local(text: &Text) -> &'static str {
    text[usize::from(crate::l10n::language()).min(2)]
}

impl Category {
    pub const FILTERS: [Self; 4] = [All, Speed, Privacy, Visual];
    pub fn label(self) -> &'static str {
        local(match self {
            All => &["Todos", "All", "Todos"],
            Speed => &["Desempenho", "Performance", "Rendimiento"],
            Privacy => &["Privacidade", "Privacy", "Privacidad"],
            Visual => &["Visual", "Appearance", "Aspecto"],
        })
    }
}

pub(super) struct Tip {
    pub category: Category,
    pub included: bool,
    pub glyph: &'static str,
    title: Text,
    summary: Text,
    instruction: Text,
}
impl Tip {
    pub fn title(&self) -> &'static str {
        local(&self.title)
    }
    pub fn summary(&self) -> &'static str {
        local(&self.summary)
    }
    pub fn instruction(&self) -> &'static str {
        local(&self.instruction)
    }
}
const fn tip(
    category: Category,
    glyph: &'static str,
    title: Text,
    summary: Text,
    instruction: Text,
) -> Tip {
    Tip {
        included: false,
        category,
        glyph,
        title,
        summary,
        instruction,
    }
}

const fn automatic(
    category: Category,
    glyph: &'static str,
    title: Text,
    summary: Text,
    instruction: Text,
) -> Tip {
    Tip {
        included: true,
        ..tip(category, glyph, title, summary, instruction)
    }
}

impl Product {
    pub const LIST: [Self; 8] = [Brave, Discord, Spotify, Edge, Teams, OneDrive, Office, Code];
    pub fn name(self) -> &'static str {
        match self {
            Brave => "Brave",
            Discord => "Discord",
            Spotify => "Spotify",
            Edge => "Microsoft Edge",
            Teams => "Microsoft Teams",
            OneDrive => "OneDrive",
            Office => "Microsoft 365",
            Code => "VS Code",
        }
    }
    pub fn matches(self, query: &str) -> bool {
        query.is_empty()
            || self.name().to_ascii_lowercase().contains(query)
            || matches!(self, Code) && "visual studio code".contains(query)
            || matches!(self, Office) && "office".contains(query)
    }
    pub fn kind(self) -> &'static str {
        local(match self {
            Brave | Edge => &["Navegador", "Browser", "Navegador"],
            Discord | Teams => &["Comunicação", "Communication", "Comunicación"],
            Spotify => &["Música", "Music", "Música"],
            OneDrive => &["Armazenamento", "Cloud storage", "Almacenamiento"],
            Office => &["Produtividade", "Productivity", "Productividad"],
            Code => &["Editor de código", "Code editor", "Editor de código"],
        })
    }
    pub(super) fn tips(self) -> &'static [Tip] {
        match self {
            Brave => &BRAVE,
            Discord => &DISCORD,
            Spotify => &SPOTIFY,
            Edge => &EDGE,
            Teams => &TEAMS,
            OneDrive => &ONEDRIVE,
            Office => &OFFICE,
            Code => &CODE,
        }
    }
    pub(super) fn has(self, filter: Category) -> bool {
        filter == All || self.tips().iter().any(|t| t.category == filter)
    }
}

const BACKGROUND: Tip = automatic(
    Speed,
    "\u{e7c4}",
    [
        "Execução em segundo plano",
        "Background activity",
        "Actividad en segundo plano",
    ],
    [
        "Encerre os apps ao fechar o navegador.",
        "Stop apps when the browser closes.",
        "Cierra las apps al salir del navegador.",
    ],
    [
        "Em Configurações, procure por “segundo plano” e desative a execução após fechar o navegador. Extensões podem deixar de enviar notificações.",
        "Search Settings for “background” and turn off running apps after closing the browser. Extensions may stop sending notifications.",
        "Busca “segundo plano” en Configuración y desactiva la ejecución al cerrar el navegador. Las extensiones podrían dejar de enviar avisos.",
    ],
);
const BRAVE: [Tip; 5] = [
    automatic(
        Speed,
        "\u{e945}",
        ["Economia de memória", "Memory saver", "Ahorro de memoria"],
        [
            "Libere RAM ocupada por abas inativas.",
            "Free up RAM used by inactive tabs.",
            "Libera la RAM de pestañas inactivas.",
        ],
        [
            "Em Configurações → Sistema → Desempenho, ative a economia de memória. As abas suspensas recarregam ao voltar. Adicione exceções para sites que precisam ficar ativos.",
            "In Settings → System → Performance, turn on Memory Saver. Sleeping tabs reload on return. Add exceptions for sites that need to stay active.",
            "En Configuración → Sistema → Rendimiento, activa el ahorro de memoria. Las pestañas suspendidas se recargan al volver. Añade excepciones para los sitios que necesites activos.",
        ],
    ),
    BACKGROUND,
    automatic(
        Privacy,
        "\u{e9d9}",
        [
            "Estatísticas de uso",
            "Usage statistics",
            "Estadísticas de uso",
        ],
        [
            "Revise o envio de métricas opcionais ao Brave.",
            "Review optional metrics shared with Brave.",
            "Revisa las métricas opcionales que recibe Brave.",
        ],
        [
            "Em Configurações → Privacidade e segurança, revise as análises de uso (P3A) e o envio diário de estatísticas. Se os controles estiverem bloqueados, confira brave://policy.",
            "Under Settings → Privacy and security, review usage analytics (P3A) and the daily usage ping. If the controls are locked, check brave://policy.",
            "En Configuración → Privacidad y seguridad, revisa el análisis de uso (P3A) y las estadísticas diarias. Si los controles están bloqueados, consulta brave://policy.",
        ],
    ),
    automatic(
        Privacy,
        "\u{e774}",
        [
            "Web Discovery Project",
            "Web Discovery Project",
            "Web Discovery Project",
        ],
        [
            "Controle a contribuição para a Busca Brave.",
            "Control contributions to Brave Search.",
            "Controla tu contribución a Brave Search.",
        ],
        [
            "Em Configurações, procure por “Web Discovery Project”. Se você participa e quer parar de contribuir com dados de navegação, desative a opção.",
            "Search Settings for “Web Discovery Project”. If enrolled, turn it off to stop contributing browsing data.",
            "Busca “Web Discovery Project” en Configuración. Si participas y quieres dejar de aportar datos de navegación, desactiva la opción.",
        ],
    ),
    tip(
        Visual,
        "\u{eb9f}",
        [
            "Imagens patrocinadas",
            "Sponsored images",
            "Imágenes patrocinadas",
        ],
        [
            "Simplifique o fundo de novas abas.",
            "Simplify the new tab background.",
            "Simplifica el fondo de las pestañas nuevas.",
        ],
        [
            "Abra uma nova aba → Personalizar → Imagem de fundo. Desative as imagens patrocinadas se a opção estiver disponível.",
            "Open a new tab → Customize → Background image. Disable sponsored images if available.",
            "Abre una pestaña nueva → Personalizar → Imagen de fondo. Desactiva las imágenes patrocinadas si están disponibles.",
        ],
    ),
];
const DISCORD: [Tip; 5] = [
    tip(
        Speed,
        "\u{e7fc}",
        [
            "Sobreposição em jogos",
            "Game overlay",
            "Superposición en juegos",
        ],
        [
            "Escolha quais jogos exibem o Discord.",
            "Choose which games display Discord.",
            "Elige qué juegos muestran Discord.",
        ],
        [
            "Em Configurações de usuário → Jogos registrados, desative a sobreposição só nos jogos com problemas. Você precisará alternar de janela para ver o chat.",
            "In User Settings → Registered Games, turn off the overlay only for affected games. Switch windows to view the chat.",
            "En Ajustes de usuario → Juegos registrados, desactiva la superposición solo en los juegos afectados. Cambia de ventana para ver el chat.",
        ],
    ),
    tip(
        Speed,
        "\u{e714}",
        ["Captura de clipes", "Clip recording", "Grabación de clips"],
        [
            "Evite gravar partidas sem necessidade.",
            "Avoid recording games unnecessarily.",
            "Evita grabaciones de partidas innecesarias.",
        ],
        [
            "Em Configurações de usuário → Clipes, se disponível, desative a captura se não grava partidas. Para salvar lances à mão, desligue apenas os clipes automáticos.",
            "In User Settings → Clips, if available, disable capture if you never record. For manual highlights, turn off only automatic clips.",
            "En Ajustes de usuario → Clips, si está disponible, desactiva la captura si no grabas partidas. Para guardar jugadas a mano, desactiva solo los clips automáticos.",
        ],
    ),
    automatic(
        Speed,
        "\u{e768}",
        [
            "Inicialização com o Windows",
            "Launch at startup",
            "Inicio con Windows",
        ],
        [
            "Abra o Discord somente quando precisar.",
            "Open Discord only when needed.",
            "Abre Discord solo cuando lo necesites.",
        ],
        [
            "Em Configurações de usuário → Configurações do Windows, desative Abrir Discord. Para receber chamadas, abra o app manualmente.",
            "In User Settings → Windows Settings, disable Open Discord. Launch the app manually to receive calls.",
            "En Ajustes de usuario → Ajustes de Windows, desactiva Abrir Discord. Abre la app para recibir llamadas.",
        ],
    ),
    tip(
        Privacy,
        "\u{e72e}",
        ["Uso de dados", "Data usage", "Uso de datos"],
        [
            "Revise a personalização e as análises.",
            "Review personalization and analytics.",
            "Revisa la personalización y el análisis.",
        ],
        [
            "Em Configurações de usuário → Dados e privacidade, desative o uso de dados para melhorar o Discord e personalizar a experiência. Em conteúdo patrocinado, desative a personalização por atividade e por dados de parceiros, quando disponível.",
            "In User Settings → Data & Privacy, turn off data use for product improvement and personalization. Under sponsored content, disable personalization based on activity and partner data where available.",
            "En Ajustes de usuario → Datos y privacidad, desactiva el uso de datos para mejoras y personalización. En contenido patrocinado, desactiva la personalización por actividad y datos de socios si está disponible.",
        ],
    ),
    tip(
        Privacy,
        "\u{e7b3}",
        [
            "Visibilidade da atividade",
            "Activity visibility",
            "Visibilidad de actividad",
        ],
        [
            "Defina quem vê o que você está jogando.",
            "Choose who sees what you play.",
            "Elige quién puede ver a qué juegas.",
        ],
        [
            "Em Configurações de usuário → Privacidade de atividade, revise o compartilhamento da atividade atual. Ocultar o jogo muda o que outras pessoas veem.",
            "In User Settings → Activity Privacy, review sharing of your current activity. Hiding a game affects what others see.",
            "En Ajustes de usuario → Privacidad de actividad, revisa cómo compartes la actividad actual. Ocultar el juego cambia lo que ven otras personas.",
        ],
    ),
];
const SPOTIFY: [Tip; 5] = [
    automatic(
        Speed,
        "\u{e768}",
        [
            "Inicialização com o Windows",
            "Launch at startup",
            "Inicio con Windows",
        ],
        [
            "Abra o Spotify só quando for ouvir música.",
            "Open Spotify only when you need it.",
            "Abre Spotify solo cuando lo necesites.",
        ],
        [
            "O lote desativa entradas de inicialização reconhecidas da versão clássica ou da Store. Confira em Configurações do Windows → Aplicativos → Inicialização.",
            "Disables recognized startup entries for the classic or Store app. Check Windows Settings → Apps → Startup.",
            "Desactiva las entradas de inicio reconocidas de la versión clásica o de la Store. Revisa Configuración de Windows → Aplicaciones → Inicio.",
        ],
    ),
    tip(
        Visual,
        "\u{e714}",
        ["Vídeos e Canvas", "Videos and Canvas", "Vídeos y Canvas"],
        [
            "Escolha o que aparece durante a reprodução.",
            "Choose visuals during playback.",
            "Elige qué ver durante la reproducción.",
        ],
        [
            "No player web, abra Perfil → Configurações → Vídeos e Canvas. Revise cada opção. A escolha afeta toda a conta e ainda pode haver anúncios em vídeo.",
            "In the web player, open Profile → Settings → Videos and Canvas. Review each option. Changes affect the entire account and video ads may still appear.",
            "En el reproductor web, abre Perfil → Configuración → Vídeos y Canvas. Los cambios afectan a toda la cuenta y aún puede haber anuncios de vídeo.",
        ],
    ),
    tip(
        Speed,
        "\u{eda2}",
        ["Cache local", "Local cache", "Caché local"],
        [
            "Gerencie o espaço usado pelo Spotify.",
            "Manage storage used by Spotify.",
            "Gestiona el espacio que ocupa Spotify.",
        ],
        [
            "Em Configurações → Armazenamento, confira o tamanho do cache. Se faltar espaço, limpe apenas o cache e preserve os downloads. Músicas podem ser baixadas novamente.",
            "In Settings → Storage, check the cache size. If space is low, clear only the cache and keep downloads. Music may be fetched again.",
            "En Configuración → Almacenamiento, revisa el tamaño de la caché. Si falta espacio, borra solo la caché y conserva las descargas. Puede que se vuelvan a descargar canciones.",
        ],
    ),
    tip(
        Privacy,
        "\u{e72e}",
        [
            "Anúncios personalizados",
            "Personalized ads",
            "Anuncios personalizados",
        ],
        [
            "Revise o uso de dados de terceiros.",
            "Review the use of third-party data.",
            "Revisa el uso de datos de terceros.",
        ],
        [
            "Na página de privacidade da sua conta Spotify, desative os anúncios personalizados. Essa escolha limita o uso de dados de terceiros e mantém a quantidade de anúncios do plano gratuito.",
            "Turn off tailored ads in your Spotify account privacy settings. This limits use of third-party data and keeps the same number of ads on the free plan.",
            "Desactiva los anuncios personalizados en la privacidad de tu cuenta de Spotify. Esto limita el uso de datos de terceros y mantiene la cantidad de anuncios del plan gratuito.",
        ],
    ),
    tip(
        Privacy,
        "\u{e7b3}",
        [
            "Atividade de escuta",
            "Listening activity",
            "Actividad de escucha",
        ],
        [
            "Controle quem vê o que você ouve.",
            "Control who sees what you listen to.",
            "Controla quién ve lo que escuchas.",
        ],
        [
            "Em Configurações → Social, revise a publicação da sua atividade de escuta. Desative o compartilhamento se preferir manter suas sessões privadas.",
            "Under Settings → Social, review publishing your listening activity. Turn sharing off to keep sessions private.",
            "En Configuración → Social, revisa la publicación de tu actividad de escucha. Desactívala si prefieres mantener tus sesiones privadas.",
        ],
    ),
];

const EDGE: [Tip; 5] = [
    automatic(
        Privacy,
        "\u{e9d9}",
        [
            "Diagnóstico e feedback",
            "Diagnostics and feedback",
            "Diagnóstico y comentarios",
        ],
        [
            "Desative diagnósticos do navegador e feedback.",
            "Turn off browser diagnostics and feedback.",
            "Desactiva los diagnósticos y los comentarios.",
        ],
        [
            "O lote define DiagnosticData como 0 e desativa UserFeedbackAllowed. Reabra o Edge e consulte edge://policy. Verifique se as políticas são aceitas na sua versão e conta.",
            "The batch sets DiagnosticData to 0 and disables UserFeedbackAllowed. Restart Edge and check edge://policy for support on your version and account.",
            "Establece DiagnosticData en 0 y desactiva UserFeedbackAllowed. Reinicia Edge y comprueba edge://policy para validar tu versión y cuenta.",
        ],
    ),
    automatic(
        Speed,
        "\u{e768}",
        ["Inicialização rápida", "Startup boost", "Inicio rápido"],
        [
            "Reduza o uso do Edge antes de abri-lo.",
            "Reduce Edge activity before launch.",
            "Reduce la actividad de Edge antes de abrirlo.",
        ],
        [
            "Em Configurações → Sistema e desempenho, desative a inicialização rápida se usa pouco o Edge. O navegador pode demorar mais para abrir.",
            "In Settings → System and performance, turn off Startup boost if you rarely use Edge. The browser may take longer to open.",
            "En Configuración → Sistema y rendimiento, desactiva el inicio rápido si usas poco Edge. El navegador puede tardar más en abrirse.",
        ],
    ),
    BACKGROUND,
    automatic(
        Speed,
        "\u{e945}",
        [
            "Abas em suspensão",
            "Sleeping tabs",
            "Pestañas en suspensión",
        ],
        [
            "Pause abas que estão sem uso.",
            "Pause tabs you are not using.",
            "Pausa las pestañas que no utilizas.",
        ],
        [
            "Em Configurações → Sistema e desempenho, procure as abas em suspensão. Se o controle estiver disponível, escolha o tempo de espera e adicione exceções para sites ativos.",
            "In Settings → System and performance, look for sleeping tabs. If available, set the delay and add exceptions for sites that must stay active.",
            "En Configuración → Sistema y rendimiento, busca las pestañas en suspensión. Si está disponible, configura la espera y las excepciones para sitios activos.",
        ],
    ),
    automatic(
        Privacy,
        "\u{e72e}",
        ["Personalização", "Personalization", "Personalización"],
        [
            "Confira como o histórico é usado.",
            "Check how your history is used.",
            "Revisa cómo se usa tu historial.",
        ],
        [
            "Em Configurações → Privacidade, pesquisa e serviços, revise a personalização. Consulte edge://policy se a organização controlar essa opção.",
            "In Settings → Privacy, search and services, review personalization. Check edge://policy if your organization manages the option.",
            "En Configuración → Privacidad, búsqueda y servicios, revisa la personalización. Consulta edge://policy si tu organización controla la opción.",
        ],
    ),
];
const TEAMS: [Tip; 3] = [
    tip(
        Privacy,
        "\u{e72e}",
        [
            "Dados de diagnóstico",
            "Diagnostic data",
            "Datos de diagnóstico",
        ],
        [
            "Confira o nível definido para a sua conta.",
            "Check the level set for your account.",
            "Revisa el nivel de tu cuenta.",
        ],
        [
            "Na conta corporativa ou escolar, o administrador pode escolher Nenhum na política de diagnóstico do Office na nuvem. A política local do Office não confirma o estado do Teams.",
            "For work or school, the administrator can select Neither in Office Cloud Policy. Local Office policy does not confirm Teams settings.",
            "Para el trabajo o la escuela, el administrador puede elegir Ninguno en las directivas de Office en la nube. La política local de Office no confirma el estado de Teams.",
        ],
    ),
    automatic(
        Speed,
        "\u{e768}",
        [
            "Inicialização automática",
            "Auto-start",
            "Inicio automático",
        ],
        [
            "Decida quando abrir o Teams.",
            "Choose when Teams opens.",
            "Decide cuándo abrir Teams.",
        ],
        [
            "Em Configurações → Geral → Sistema, desative o início automático se usa o Teams ocasionalmente. Abra o app antes de receber chamadas.",
            "Under Settings → General → System, disable auto-start if you rarely use Teams. Open the app before expecting calls.",
            "En Configuración → General → Sistema, desactiva el inicio automático si usas Teams ocasionalmente. Abre la app antes de recibir llamadas.",
        ],
    ),
    tip(
        Speed,
        "\u{e7c4}",
        [
            "Execução ao fechar",
            "Keep running on close",
            "Ejecución al cerrar",
        ],
        [
            "Revise a atividade em segundo plano.",
            "Review background activity.",
            "Revisa la actividad en segundo plano.",
        ],
        [
            "Em Configurações → Geral → Sistema, revise a opção de manter o Teams em execução ao fechar. Mantenha-a ativa se precisar de avisos e chamadas.",
            "Under Settings → General → System, review keeping Teams running on close. Leave it on if you need notifications and calls.",
            "En Configuración → General → Sistema, revisa la opción de mantener Teams en ejecución al cerrar. Déjala activa si necesitas avisos y llamadas.",
        ],
    ),
];
const ONEDRIVE: [Tip; 2] = [
    automatic(
        Speed,
        "\u{e945}",
        ["Pausa automática", "Automatic pause", "Pausa automática"],
        [
            "Poupe bateria e dados em redes limitadas.",
            "Save battery and metered data.",
            "Ahorra batería y datos en redes medidas.",
        ],
        [
            "Mantém a pausa automática em redes limitadas e no modo de economia de bateria. O envio à nuvem pode atrasar. É o padrão em muitas instalações.",
            "Keeps auto-pause on metered networks and battery saver. Cloud uploads may be delayed. This is already the default on many devices.",
            "Mantiene la pausa automática en redes medidas y en modo de ahorro. Las cargas pueden retrasarse. Ya es el valor habitual en muchos equipos.",
        ],
    ),
    tip(
        Speed,
        "\u{e895}",
        [
            "Pausa na sincronização",
            "Pause sync",
            "Pausar la sincronización",
        ],
        [
            "Adie transferências durante uma partida.",
            "Delay transfers while you play.",
            "Aplaza transferencias durante una partida.",
        ],
        [
            "No ícone do OneDrive na barra de tarefas, abra a engrenagem → Pausar sincronização. Escolha 2, 8 ou 24 horas. Os arquivos só voltam a ser enviados à nuvem após a retomada.",
            "From the OneDrive taskbar icon, open the gear → Pause syncing. Choose 2, 8 or 24 hours. Files will upload to the cloud when syncing resumes.",
            "En el icono de OneDrive de la barra de tareas, abre el engranaje → Pausar la sincronización. Elige 2, 8 o 24 horas. Los archivos se subirán al reanudar.",
        ],
    ),
];
const OFFICE: [Tip; 1] = [automatic(
    Privacy,
    "\u{e9d9}",
    [
        "Diagnóstico opcional",
        "Optional diagnostics",
        "Diagnóstico opcional",
    ],
    [
        "Confira os dados enviados à Microsoft.",
        "Review data sent to Microsoft.",
        "Revisa los datos enviados a Microsoft.",
    ],
    [
        "No Word ou Excel, abra Arquivo → Conta → Privacidade da conta → Gerenciar configurações. Revise os dados de diagnóstico opcionais. Sua organização pode controlar esta opção.",
        "In Word or Excel, open File → Account → Account Privacy → Manage Settings. Review optional diagnostic data. Your organization may manage this option.",
        "En Word o Excel, abre Archivo → Cuenta → Privacidad de la cuenta → Administrar configuración. Revisa los datos de diagnóstico opcionales. Tu organización puede controlar esta opción.",
    ],
)];
const CODE: [Tip; 2] = [
    automatic(
        Privacy,
        "\u{e939}",
        [
            "Feedback e pesquisas",
            "Feedback and surveys",
            "Comentarios y encuestas",
        ],
        [
            "Desative os pedidos de feedback do editor.",
            "Turn off editor feedback prompts.",
            "Desactiva las solicitudes de comentarios.",
        ],
        [
            "O lote desativa EnableFeedback, inclusive o relato de problemas pelo editor. Verifique a política em Developer: Policy Diagnostics. Disponível a partir da versão 1.99.",
            "Disables EnableFeedback, including the issue reporter. Check Developer: Policy Diagnostics. Requires version 1.99 or later.",
            "Desactiva EnableFeedback, incluido el informe de problemas. Revisa Developer: Policy Diagnostics. Requiere la versión 1.99 o posterior.",
        ],
    ),
    automatic(
        Privacy,
        "\u{e9d9}",
        [
            "Telemetria do editor",
            "Editor telemetry",
            "Telemetría del editor",
        ],
        [
            "Controle o envio de dados de uso e erros.",
            "Manage usage and error reporting.",
            "Controla los envíos de datos de uso y errores.",
        ],
        [
            "Abra as preferências do usuário com Ctrl + vírgula. Busque telemetry.telemetryLevel e escolha off para desativar a telemetria do editor. Extensões podem ter controles próprios.",
            "Open user settings with Ctrl + comma. Search for telemetry.telemetryLevel and choose off to disable editor telemetry. Extensions may have separate controls.",
            "Abre los ajustes de usuario con Ctrl + coma. Busca telemetry.telemetryLevel y elige off para desactivar la telemetría del editor. Las extensiones pueden tener sus propios controles.",
        ],
    ),
];
