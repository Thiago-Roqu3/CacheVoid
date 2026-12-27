use super::{Setting, Target::*};

#[derive(PartialEq, Eq, Clone, Copy, Debug, Hash)]
pub(super) enum Group {
    Interface,
    Games,
    Input,
    Explorer,
    Privacy,
    Apps,
}

impl Group {
    pub fn label(self) -> &'static str {
        let titles = match self {
            Self::Interface => ["Interface", "Interface", "Interfaz"],
            Self::Games => ["Jogos", "Games", "Juegos"],
            Self::Input => ["Mouse e teclado", "Mouse and keyboard", "Ratón y teclado"],
            Self::Explorer => [
                "Explorador e barra",
                "Explorer and taskbar",
                "Explorador y barra",
            ],
            Self::Privacy => ["Privacidade", "Privacy", "Privacidad"],
            Self::Apps => [
                "Windows e aplicativos",
                "Windows and apps",
                "Windows y aplicaciones",
            ],
        };
        titles[usize::from(crate::l10n::language().min(2))]
    }
}

pub(super) const SETTINGS: &[Setting] = &[
    Setting {
        group: Group::Interface,
        path: r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        name: "AppsUseLightTheme",
        target: Number(0),
        labels: [
            "Tema escuro nos aplicativos",
            "Dark theme in apps",
            "Tema oscuro en aplicaciones",
        ],
    },
    Setting {
        group: Group::Interface,
        path: r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        name: "SystemUsesLightTheme",
        target: Number(0),
        labels: [
            "Tema escuro no Windows",
            "Windows dark theme",
            "Tema oscuro de Windows",
        ],
    },
    Setting {
        group: Group::Interface,
        path: r"Control Panel\Desktop",
        name: "WindowArrangementActive",
        target: Text("1"),
        labels: [
            "Ativar encaixe de janelas",
            "Enable window snapping",
            "Activar ajuste de ventanas",
        ],
    },
    Setting {
        group: Group::Interface,
        path: r"Control Panel\Accessibility",
        name: "DynamicScrollbars",
        target: Number(0),
        labels: [
            "Manter barras de rolagem visíveis",
            "Always show scrollbars",
            "Mostrar siempre las barras de desplazamiento",
        ],
    },
    Setting {
        group: Group::Interface,
        path: r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        name: "EnableTransparency",
        target: Number(0),
        labels: [
            "Desligar transparência",
            "Disable transparency",
            "Desactivar transparencia",
        ],
    },
    Setting {
        group: Group::Interface,
        path: r"Control Panel\Desktop\WindowMetrics",
        name: "MinAnimate",
        target: Text("0"),
        labels: [
            "Reduzir animação das janelas",
            "Reduce window animation",
            "Reducir animación de ventanas",
        ],
    },
    Setting {
        group: Group::Interface,
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        name: "TaskbarAnimations",
        target: Number(0),
        labels: [
            "Desligar animações da barra",
            "Disable taskbar animations",
            "Desactivar animaciones de la barra",
        ],
    },
    Setting {
        group: Group::Interface,
        path: r"Control Panel\Desktop",
        name: "MenuShowDelay",
        target: Text("0"),
        labels: [
            "Abrir submenus sem atraso (0 ms)",
            "Open submenus without delay (0 ms)",
            "Abrir submenús sin demora (0 ms)",
        ],
    },
    Setting {
        group: Group::Interface,
        path: r"Control Panel\Desktop",
        name: "DragFullWindows",
        target: Text("0"),
        labels: [
            "Mostrar só o contorno ao arrastar janelas",
            "Show only outlines while dragging windows",
            "Mostrar solo el contorno al arrastrar ventanas",
        ],
    },
    Setting {
        group: Group::Interface,
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects",
        name: "VisualFXSetting",
        target: Number(2),
        labels: [
            "Preferir desempenho nos efeitos visuais",
            "Favor performance in visual effects",
            "Preferir rendimiento visual",
        ],
    },
    Setting {
        group: Group::Interface,
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings",
        name: "TaskbarEndTask",
        target: Number(1),
        labels: [
            "Exibir Encerrar tarefa no Windows 11",
            "Show End task on Windows 11",
            "Mostrar Finalizar tarea en Windows 11",
        ],
    },
    Setting {
        group: Group::Interface,
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        name: "ListviewAlphaSelect",
        target: Number(0),
        labels: [
            "Usar seleção sem transparência no Explorador",
            "Use opaque selection in Explorer",
            "Usar selección opaca en el Explorador",
        ],
    },
    Setting {
        group: Group::Interface,
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        name: "ListviewShadow",
        target: Number(0),
        labels: [
            "Remover sombras dos textos dos ícones",
            "Remove desktop icon label shadows",
            "Quitar sombras del texto de los iconos",
        ],
    },
    Setting {
        group: Group::Interface,
        path: r"Software\Microsoft\Windows\DWM",
        name: "EnableAeroPeek",
        target: Number(0),
        labels: [
            "Desativar prévia da área de trabalho (Peek)",
            "Disable desktop Peek",
            "Desactivar la vista previa del escritorio (Peek)",
        ],
    },
    Setting {
        group: Group::Games,
        path: r"Software\Microsoft\Windows\CurrentVersion\GameDVR",
        name: "AppCaptureEnabled",
        target: Number(0),
        labels: [
            "Desativar captura de jogos",
            "Disable game recording",
            "Desactivar grabación de juegos",
        ],
    },
    Setting {
        group: Group::Games,
        path: r"Software\Microsoft\GameBar",
        name: "UseNexusForGameBarEnabled",
        target: Number(0),
        labels: [
            "Desligar atalho do controle para Game Bar",
            "Disable controller Game Bar shortcut",
            "Desactivar acceso del mando a Game Bar",
        ],
    },
    Setting {
        group: Group::Games,
        path: r"Software\Microsoft\GameBar",
        name: "AutoGameModeEnabled",
        target: Number(1),
        labels: [
            "Ativar Modo de Jogo",
            "Enable Game Mode",
            "Activar Modo Juego",
        ],
    },
    Setting {
        group: Group::Games,
        path: r"Software\Microsoft\GameBar",
        name: "ShowStartupPanel",
        target: Number(0),
        labels: [
            "Ocultar painel inicial da Game Bar",
            "Hide Game Bar startup panel",
            "Ocultar panel inicial de Game Bar",
        ],
    },
    Setting {
        group: Group::Games,
        path: r"Software\Microsoft\GameBar",
        name: "AllowAutoGameMode",
        target: Number(1),
        labels: [
            "Permitir o Modo de Jogo automático",
            "Allow automatic Game Mode",
            "Permitir el Modo Juego automático",
        ],
    },
    Setting {
        group: Group::Games,
        path: r"Software\Microsoft\DirectX\UserGpuPreferences",
        name: "DirectXUserGlobalSettings",
        target: Windowed,
        labels: [
            "Otimizar jogos em janela (DirectX 10 e 11)",
            "Optimize windowed games (DirectX 10 and 11)",
            "Optimizar juegos en ventana (DirectX 10 y 11)",
        ],
    },
    Setting {
        group: Group::Input,
        path: r"Control Panel\Mouse",
        name: "MouseSpeed",
        target: Text("0"),
        labels: [
            "Desligar aceleração do mouse",
            "Disable mouse acceleration",
            "Desactivar aceleración del ratón",
        ],
    },
    Setting {
        group: Group::Input,
        path: r"Control Panel\Keyboard",
        name: "KeyboardDelay",
        target: Text("0"),
        labels: [
            "Usar menor atraso de repetição",
            "Shortest key repeat delay",
            "Menor retraso de repetición",
        ],
    },
    Setting {
        group: Group::Input,
        path: r"Control Panel\Keyboard",
        name: "KeyboardSpeed",
        target: Text("31"),
        labels: [
            "Usar repetição rápida de teclas",
            "Fast key repeat",
            "Repetición rápida de teclas",
        ],
    },
    Setting {
        group: Group::Input,
        path: r"Control Panel\Mouse",
        name: "MouseThreshold1",
        target: Text("0"),
        labels: [
            "Zerar o primeiro limite de aceleração do mouse",
            "Zero the first mouse acceleration threshold",
            "Poner a cero el primer umbral de aceleración del ratón",
        ],
    },
    Setting {
        group: Group::Input,
        path: r"Control Panel\Mouse",
        name: "MouseThreshold2",
        target: Text("0"),
        labels: [
            "Zerar o segundo limite de aceleração do mouse",
            "Zero the second mouse acceleration threshold",
            "Poner a cero el segundo umbral de aceleración del ratón",
        ],
    },
    Setting {
        group: Group::Input,
        path: r"Control Panel\Accessibility\StickyKeys",
        name: "Flags",
        target: Shortcut,
        labels: [
            "Desativar atalho de Teclas de Aderência (5 × Shift)",
            "Disable Sticky Keys shortcut (5 × Shift)",
            "Desactivar el atajo de Teclas especiales (5 × Mayús)",
        ],
    },
    Setting {
        group: Group::Input,
        path: r"Control Panel\Accessibility\Keyboard Response",
        name: "Flags",
        target: Shortcut,
        labels: [
            "Desativar atalho de Teclas de Filtragem (Shift direito)",
            "Disable Filter Keys shortcut (right Shift)",
            "Desactivar el atajo de Teclas filtro (Mayús derecho)",
        ],
    },
    Setting {
        group: Group::Input,
        path: r"Control Panel\Accessibility\ToggleKeys",
        name: "Flags",
        target: Shortcut,
        labels: [
            "Desativar atalho de Teclas de Alternância (Num Lock)",
            "Disable Toggle Keys shortcut (Num Lock)",
            "Desactivar el atajo de Teclas de alternancia (Bloq Num)",
        ],
    },
    Setting {
        group: Group::Explorer,
        path: r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\Bags\AllFolders\Shell",
        name: "FolderType",
        target: Text("NotSpecified"),
        labels: [
            "Usar visualização geral para pastas sem layout salvo",
            "Use general view for folders without a saved layout",
            "Usar la vista general en carpetas sin diseño guardado",
        ],
    },
    Setting {
        group: Group::Explorer,
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        name: "ShowTaskViewButton",
        target: Number(0),
        labels: [
            "Ocultar botão de Visão de Tarefas",
            "Hide Task View button",
            "Ocultar el botón Vista de tareas",
        ],
    },
    Setting {
        group: Group::Explorer,
        path: r"Software\Microsoft\Windows\CurrentVersion\Search",
        name: "SearchboxTaskbarMode",
        target: Number(0),
        labels: [
            "Ocultar caixa de pesquisa da barra",
            "Hide taskbar search box",
            "Ocultar la búsqueda en la barra de tareas",
        ],
    },
    Setting {
        group: Group::Explorer,
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        name: "Hidden",
        target: Number(1),
        labels: [
            "Mostrar arquivos ocultos",
            "Show hidden files",
            "Mostrar archivos ocultos",
        ],
    },
    Setting {
        group: Group::Explorer,
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        name: "HideFileExt",
        target: Number(0),
        labels: [
            "Mostrar extensões de arquivos conhecidos",
            "Show known file extensions",
            "Mostrar extensiones de archivos conocidos",
        ],
    },
    Setting {
        group: Group::Privacy,
        path: r"Software\Microsoft\Windows\CurrentVersion\Privacy",
        name: "TailoredExperiencesWithDiagnosticDataEnabled",
        target: Number(0),
        labels: [
            "Desativar personalização com dados de diagnóstico",
            "Disable personalization using diagnostic data",
            "Desactivar personalización con datos de diagnóstico",
        ],
    },
    Setting {
        group: Group::Privacy,
        path: r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo",
        name: "Enabled",
        target: Number(0),
        labels: [
            "Desligar ID de publicidade",
            "Disable advertising ID",
            "Desactivar ID de publicidad",
        ],
    },
    Setting {
        group: Group::Privacy,
        path: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        name: "SystemPaneSuggestionsEnabled",
        target: Number(0),
        labels: [
            "Ocultar sugestões do sistema",
            "Hide system suggestions",
            "Ocultar sugerencias",
        ],
    },
    Setting {
        group: Group::Privacy,
        path: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        name: "SilentInstalledAppsEnabled",
        target: Number(0),
        labels: [
            "Bloquear instalação de apps sugeridos",
            "Disable suggested app installs",
            "Evitar instalar apps sugeridas",
        ],
    },
    Setting {
        group: Group::Privacy,
        path: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        name: "RotatingLockScreenEnabled",
        target: Number(0),
        labels: [
            "Desligar rotação da tela de bloqueio",
            "Disable lock screen rotation",
            "Desactivar rotación del bloqueo",
        ],
    },
    Setting {
        group: Group::Privacy,
        path: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager",
        name: "RotatingLockScreenOverlayEnabled",
        target: Number(0),
        labels: [
            "Ocultar dicas da tela de bloqueio",
            "Hide lock screen tips",
            "Ocultar consejos de bloqueo",
        ],
    },
    Setting {
        group: Group::Privacy,
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        name: "Start_TrackProgs",
        target: Number(0),
        labels: [
            "Desativar histórico de abertura de aplicativos",
            "Disable app launch tracking",
            "Desactivar el seguimiento del inicio de aplicaciones",
        ],
    },
    Setting {
        group: Group::Privacy,
        path: r"Software\Microsoft\Windows\CurrentVersion\Search",
        name: "BingSearchEnabled",
        target: Number(0),
        labels: [
            "Desativar resultados do Bing na busca legada",
            "Disable Bing results in legacy search",
            "Desactivar Bing en la búsqueda clásica",
        ],
    },
    Setting {
        group: Group::Privacy,
        path: r"Software\Microsoft\Siuf\Rules",
        name: "NumberOfSIUFInPeriod",
        target: Number(0),
        labels: [
            "Reduzir solicitações de feedback do Windows",
            "Reduce Windows feedback prompts",
            "Reducir las solicitudes de comentarios de Windows",
        ],
    },
    Setting {
        group: Group::Privacy,
        path: r"Software\Microsoft\Input\TIPC",
        name: "Enabled",
        target: Number(0),
        labels: [
            "Limitar envio de dados de digitação",
            "Limit typing data collection",
            "Limitar el envío de datos de escritura",
        ],
    },
    Setting {
        group: Group::Privacy,
        path: r"Software\Microsoft\InputPersonalization",
        name: "RestrictImplicitTextCollection",
        target: Number(1),
        labels: [
            "Limitar personalização pela digitação",
            "Limit personalization based on typing",
            "Limitar la personalización mediante escritura",
        ],
    },
    Setting {
        group: Group::Privacy,
        path: r"Software\Microsoft\InputPersonalization",
        name: "RestrictImplicitInkCollection",
        target: Number(1),
        labels: [
            "Limitar personalização pela escrita à mão",
            "Limit handwriting personalization",
            "Limitar la personalización de escritura a mano",
        ],
    },
    Setting {
        group: Group::Apps,
        path: r"Software\Policies\Microsoft\Windows\Explorer",
        name: "HideRecommendedSection",
        target: Number(1),
        labels: [
            "Ocultar recomendações no Iniciar",
            "Hide Start recommendations",
            "Ocultar recomendaciones de Inicio",
        ],
    },
    Setting {
        group: Group::Apps,
        path: r"Software\Policies\Microsoft\Windows\Explorer",
        name: "DisableSearchBoxSuggestions",
        target: Number(1),
        labels: [
            "Limitar sugestões online na busca",
            "Limit online search suggestions",
            "Limitar sugerencias en línea",
        ],
    },
    Setting {
        group: Group::Apps,
        path: r"Software\Microsoft\Office\16.0\Common\Telemetry",
        name: "EnableLogging",
        target: Number(0),
        labels: [
            "Desligar registro de telemetria do Office 16",
            "Disable Office 16 telemetry logging",
            "Desactivar registro de telemetría de Office 16",
        ],
    },
    Setting {
        group: Group::Apps,
        path: r"Software\Microsoft\Office\16.0\Common\Feedback",
        name: "Enabled",
        target: Number(0),
        labels: [
            "Desligar feedback do Office 16",
            "Disable Office 16 feedback",
            "Desactivar comentarios de Office 16",
        ],
    },
    Setting {
        group: Group::Apps,
        path: r"Environment",
        name: "POWERSHELL_TELEMETRY_OPTOUT",
        target: Text("1"),
        labels: [
            "Recusar telemetria do PowerShell 7",
            "Opt out of PowerShell 7 telemetry",
            "Rechazar telemetría de PowerShell 7",
        ],
    },
    Setting {
        group: Group::Apps,
        path: r"Software\Policies\Microsoft\Windows\WindowsCopilot",
        name: "TurnOffWindowsCopilot",
        target: Number(1),
        labels: [
            "Desativar integração antiga do Copilot",
            "Disable legacy Copilot integration",
            "Desactivar integración antigua de Copilot",
        ],
    },
    Setting {
        group: Group::Apps,
        path: r"Software\Microsoft\Windows\CurrentVersion\Policies\Paint",
        name: "DisableCocreator",
        target: Number(1),
        labels: [
            "Desligar Cocreator no Paint",
            "Disable Paint Cocreator",
            "Desactivar Cocreator en Paint",
        ],
    },
];
