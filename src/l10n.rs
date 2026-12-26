use std::sync::atomic::{AtomicU8, Ordering};
static LANG: AtomicU8 = AtomicU8::new(0);
pub fn set(lang: u8) {
    LANG.store(lang, Ordering::Relaxed)
}
pub fn t(pt: &'static str) -> &'static str {
    let lang = LANG.load(Ordering::Relaxed);
    if lang == 0 {
        return pt;
    }
    let pair = match pt {
        "Temporários de apps" => ["App temporary files", "Temporales de apps"],
        "Limpeza rápida (revisar)" => ["Quick cleanup (review)", "Limpieza rápida (revisar)"],
        "Navegadores" => ["Browsers", "Navegadores"],
        "Início" => ["Home", "Inicio"],
        "Desenvolvimento" => ["Development", "Desarrollo"],
        "Todos os discos" => ["All drives", "Todos los discos"],
        "Armazenamento" => ["Storage", "Almacenamiento"],
        "Acesso rápido" => ["Quick access", "Acceso rápido"],
        "Otimização do PC" => ["PC optimization", "Optimización del PC"],
        "Memória" => ["Memory", "Memoria"],
        "Gerenciador de Tarefas" => ["Task Manager", "Administrador de tareas"],
        "Aplicativos de inicialização" => ["Startup apps", "Aplicaciones de inicio"],
        "Modo de energia" => ["Power mode", "Modo de energía"],
        "Não foi possível abrir o painel do Windows." => [
            "Could not open Windows settings.",
            "No se pudo abrir el panel de Windows.",
        ],
        "Total encontrado" => ["Total found", "Total encontrado"],
        "Reconhecidos" => ["Recognized", "Reconocidos"],
        "Revisão manual" => ["Manual review", "Revisión manual"],
        "Limpando os itens selecionados" => [
            "Cleaning selected items",
            "Limpiando elementos seleccionados",
        ],
        "Analisando o armazenamento" => ["Analyzing storage", "Analizando almacenamiento"],
        "Cancelar busca" => ["Cancel search", "Cancelar búsqueda"],
        "Analisar novamente" => ["Scan again", "Volver a analizar"],
        "IDEs e ferramentas" => ["IDEs and tools", "IDE y herramientas"],
        "Outra IDE" => ["Other IDE", "Otro IDE"],
        "Feche a IDE antes de limpar." => [
            "Close the IDE before cleaning.",
            "Cierra el IDE antes de limpiar.",
        ],
        "Android Studio, JetBrains, VS Code e outras" => [
            "Android Studio, JetBrains, VS Code and others",
            "Android Studio, JetBrains, VS Code y otros",
        ],
        "Caminho da pasta de dados da IDE" => ["IDE data folder path", "Ruta de datos del IDE"],
        "Buscar caches" => ["Find caches", "Buscar cachés"],
        "Informe a pasta de dados. A raiz indicada será preservada." => [
            "Enter the data folder. Its root will be preserved.",
            "Introduce la carpeta de datos. Se conservará la raíz.",
        ],
        "Resultado da limpeza" => ["Cleanup results", "Resultado de limpieza"],
        "Resultado da análise" => ["Scan results", "Resultados del análisis"],
        "Buscar por aplicativo, arquivo ou caminho" => [
            "Search by app, file or path",
            "Buscar por app, archivo o ruta",
        ],
        "Todas as categorias" => ["All categories", "Todas las categorías"],
        "Selecionar tudo" => ["Select all", "Seleccionar todo"],
        "Marca todos os itens visíveis, inclusive os de revisão manual." => [
            "Includes all visible items, even manual review items.",
            "Incluye todos los elementos visibles, incluso los de revisión manual.",
        ],
        "Limpar seleção" => ["Clear selection", "Borrar selección"],
        "Nenhum resultado para este filtro." => [
            "No matches for this filter.",
            "Sin resultados para este filtro.",
        ],
        "Revisar seleção" => ["Review selection", "Revisar selección"],
        "A exclusão é permanente. Confira os caminhos e feche os aplicativos." => [
            "Deletion is permanent. Check paths and close apps.",
            "La eliminación es permanente. Revisa las rutas y cierra las apps.",
        ],
        "A lista inclui seleções ocultas pelos filtros. Desmarque o que deseja manter." => [
            "Includes selections hidden by filters. Uncheck items to keep.",
            "Incluye selecciones ocultas por filtros. Desmarca lo que quieras conservar.",
        ],
        "Volte à lista para escolher outros itens." => [
            "Return to the list to choose other items.",
            "Vuelve a la lista para elegir otros elementos.",
        ],
        "Confirmo a exclusão permanente dos itens marcados, inclusive os de revisão manual." => [
            "I confirm permanent deletion of all checked items, including manual review items.",
            "Confirmo la eliminación permanente de lo marcado, incluidos los elementos de revisión manual.",
        ],
        "Proteções indisponíveis. Verifique as configurações." => [
            "Protections unavailable. Check settings.",
            "Protecciones no disponibles. Revisa los ajustes.",
        ],
        "Voltar" => ["Back", "Volver"],
        "Excluir permanentemente" => ["Delete permanently", "Eliminar permanentemente"],
        "Cancelar análise" => ["Cancel scan", "Cancelar análisis"],
        "Analisando…" => ["Scanning…", "Analizando…"],
        "Estimativa sem os apps detectados em uso" => [
            "Estimate excluding apps detected in use",
            "Estimación sin apps en uso",
        ],
        "Revisar e limpar" => ["Review and clean", "Revisar y limpiar"],
        "Ver todos os itens" => ["View all items", "Ver todo"],
        "Pouco espaço" => ["Low space", "Poco espacio"],
        "Atenção" => ["Warning", "Atención"],
        "Espaço adequado" => ["Enough space", "Espacio suficiente"],
        "Maiores caches por app" => ["Largest caches by app", "Mayores cachés por app"],
        "Identificando aplicativos…" => ["Identifying apps…", "Identificando apps…"],
        "Nenhum app identificado." => ["No apps identified.", "Sin apps identificadas."],
        "Itens reconhecidos em todos os discos" => [
            "Recognized items on all drives",
            "Elementos reconocidos en todos los discos",
        ],
        "Última limpeza" => ["Last cleanup", "Última limpieza"],
        "Nenhuma limpeza registrada" => ["No cleanups recorded", "Sin limpiezas registradas"],
        "Não foi possível salvar o histórico local." => [
            "Could not save local history.",
            "No se pudo guardar el historial.",
        ],
        "O gráfico aparece após duas medições." => [
            "Chart available after two measurements.",
            "Gráfico disponible tras dos mediciones.",
        ],
        "Aplicativos" => ["Apps", "Aplicaciones"],
        "Analisador" => ["Analyzer", "Analizador"],
        "Histórico" => ["History", "Historial"],
        "Ajustes" => ["Settings", "Ajustes"],
        "Operação interrompida" => ["Operation interrupted", "Operación interrumpida"],
        "Falha ao gravar medições" => {
            ["Failed to save measurements", "Error al guardar mediciones"]
        }
        "Configurações salvas" => ["Settings saved", "Ajustes guardados"],
        "Nenhum item disponível neste perfil." => [
            "No items available for this profile.",
            "No hay elementos para este perfil.",
        ],
        "Agrupamento estimado pelos caminhos da busca atual." => [
            "Groups estimated from current scan paths.",
            "Grupos estimados por las rutas actuales.",
        ],
        "Analisar todos os discos" => ["Scan all drives", "Analizar todos los discos"],
        "Buscar aplicativo" => ["Search apps", "Buscar app"],
        "Revisar" => ["Review", "Revisar"],
        "Outros" => ["Others", "Otros"],
        "Proteger" => ["Protect", "Proteger"],
        "Perfil de limpeza" => ["Cleanup profile", "Perfil de limpieza"],
        "Caches web reconhecidos e temporários antigos." => [
            "Known web caches and old temporary files.",
            "Cachés web conocidas y temporales antiguos.",
        ],
        "Inclui gráficos e Windows, preservando dependências de desenvolvimento." => [
            "Includes graphics and Windows. Keeps development dependencies.",
            "Incluye gráficos y Windows. Conserva dependencias de desarrollo.",
        ],
        "Inclui desenvolvimento. Pode exigir downloads e recompilações." => [
            "Includes development. May require downloads and rebuilds.",
            "Incluye desarrollo. Puede requerir descargas y recompilaciones.",
        ],
        "Marque os grupos do perfil." => ["Choose profile groups.", "Elige los grupos del perfil."],
        "Exclusões" => ["Exclusions", "Exclusiones"],
        "As proteções também impedem a exclusão de uma pasta que contém um item protegido." => {
            [
                "Parent folders of protected items are also protected.",
                "También se protegen las carpetas que contienen elementos protegidos.",
            ]
        }
        "Caminho de arquivo ou pasta" => ["File or folder path", "Ruta de archivo o carpeta"],
        "Caminho inválido" => ["Invalid path", "Ruta inválida"],
        "Remover" => ["Remove", "Quitar"],
        "Verificar atualizações no GitHub ao abrir" => [
            "Check GitHub for updates at startup",
            "Buscar actualizaciones en GitHub al iniciar",
        ],
        "Verificar atualização" => ["Check for updates", "Buscar actualización"],
        "Salvar ajustes" => ["Save settings", "Guardar ajustes"],
        "Histórico de limpezas" => ["Cleanup history", "Historial de limpieza"],
        "A variação do espaço livre inclui outras gravações ocorridas durante a limpeza." => [
            "Free space changes include other writes during cleanup.",
            "La variación de espacio incluye otras escrituras durante la limpieza.",
        ],
        "Ativar monitoramento" => ["Enable monitoring", "Activar monitoreo"],
        "Modo silencioso" => ["Silent mode", "Modo silencioso"],
        "Pausar em jogos e apresentações em tela cheia" => [
            "Pause during games and full-screen presentations",
            "Pausar en juegos y presentaciones a pantalla completa",
        ],
        "Abrir na bandeja ao entrar no Windows" => [
            "Start in tray on Windows sign-in",
            "Iniciar en la bandeja al entrar en Windows",
        ],
        "Sem agenda" => ["No schedule", "Sin horario"],
        "Diário" => ["Daily", "Diario"],
        "Semanal" => ["Weekly", "Semanal"],
        "A cada 30 dias" => ["Every 30 days", "Cada 30 días"],
        "Alerta de espaço livre (GiB)" => {
            ["Free space alert (GiB)", "Alerta de espacio libre (GiB)"]
        }
        "Crescimento por app (MiB)" => ["Growth per app (MiB)", "Crecimiento por app (MiB)"],
        "Zero desativa o limite. Verificação de crescimento a cada hora." => [
            "Zero disables the limit. Growth checked hourly.",
            "Cero desactiva el límite. Se comprueba cada hora.",
        ],
        "Ao fechar um processo, ex. chrome.exe" => [
            "On process exit, e.g. chrome.exe",
            "Al cerrar un proceso, p. ej. chrome.exe",
        ],
        "Salvar automação" => ["Save automation", "Guardar automatización"],
        "Revisar perfil agora" => ["Review profile now", "Revisar perfil ahora"],
        "Caches de jogos, drivers e launchers" => [
            "Game, driver and launcher caches",
            "Cachés de juegos, drivers y lanzadores",
        ],
        "Saves e configurações são protegidos. Jogos e capturas são apenas para consulta." => [
            "Saves and settings are protected. Games and captures are read-only.",
            "Partidas y ajustes protegidos. Juegos y capturas de solo lectura.",
        ],
        "Consultar uso do Docker" => ["Check Docker usage", "Consultar uso de Docker"],
        "Limpar cache do Docker" => ["Clear Docker cache", "Limpiar caché de Docker"],
        "Pasta ou unidade • vazio para todos os discos" => [
            "Folder or drive • blank for all drives",
            "Carpeta o unidad • vacío para todos",
        ],
        "Cancelar" => ["Cancel", "Cancelar"],
        "Analisar" => ["Analyze", "Analizar"],
        "Análise em andamento" => ["Scan in progress", "Análisis en curso"],
        "Mínimo" => ["Minimum", "Mínimo"],
        "Idade" => ["Age", "Edad"],
        "Comparar conteúdo (SHA-256)" => {
            ["Compare contents (SHA-256)", "Comparar contenido (SHA-256)"]
        }
        "Comparar a última análise com uma medição anterior da mesma pasta." => [
            "Compare the latest scan to an earlier measurement of the same folder.",
            "Compara el último análisis con uno anterior de la misma carpeta.",
        ],
        "Ative a comparação de conteúdo antes da análise. O limite de tamanho se aplica." => [
            "Enable content comparison before scanning. Size limit applies.",
            "Activa la comparación antes de analizar. Se aplica el límite de tamaño.",
        ],
        "Pastas antigas são indícios, não uma confirmação de desinstalação." => [
            "Old folders do not prove that an app was uninstalled.",
            "Las carpetas antiguas no confirman una desinstalación.",
        ],
        "Clique em uma área e analise novamente para entrar na pasta." => [
            "Click an area and scan again to explore the folder.",
            "Haz clic en un área y analiza de nuevo para abrir la carpeta.",
        ],
        "Abrir pasta" => ["Open folder", "Abrir carpeta"],
        "Revisar exclusão" => ["Review deletion", "Revisar eliminación"],
        "Aguarde o fim da análise atual." => [
            "Wait for the current scan to finish.",
            "Espera a que termine el análisis.",
        ],
        "Mapa" => ["Map", "Mapa"],
        "Arquivos grandes" => ["Large files", "Archivos grandes"],
        "Antigos" => ["Old files", "Antiguos"],
        "Pastas vazias" => ["Empty folders", "Carpetas vacías"],
        "Duplicados" => ["Duplicates", "Duplicados"],
        "Crescimento" => ["Growth", "Crecimiento"],
        "Projetos" => ["Projects", "Proyectos"],
        "Compilações" => ["Builds", "Compilaciones"],
        "Ambientes Python" => ["Python environments", "Entornos Python"],
        "SDKs e emuladores" => ["SDKs and emulators", "SDK y emuladores"],
        "Dependências repetidas" => ["Repeated dependencies", "Dependencias repetidas"],
        "Jogos" => ["Games", "Juegos"],
        "Capturas" => ["Captures", "Capturas"],
        "Possíveis resíduos" => ["Possible leftovers", "Posibles residuos"],
        "Possível projeto inativo" => ["Possibly inactive project", "Posible proyecto inactivo"],
        "Ambiente antigo" => ["Old environment", "Entorno antiguo"],
        "Verificar versão" => ["Check version", "Verificar versión"],
        "Dados antigos. Verifique se o app ainda está instalado." => [
            "Old data. Check whether the app is still installed.",
            "Datos antiguos. Comprueba si la app sigue instalada.",
        ],
        "Mesmo nome em várias pastas" => [
            "Same name in multiple folders",
            "Mismo nombre en varias carpetas",
        ],
        "Rápida" => ["Quick", "Rápida"],
        "Equilibrada" => ["Balanced", "Equilibrada"],
        "Profunda" => ["Deep", "Profunda"],
        "Personalizada" => ["Custom", "Personalizada"],
        "Temporários recentes" => ["Recent temporary files", "Temporales recientes"],
        "Temporários" => ["Temporary files", "Temporales"],
        "Resíduos antigos" => ["Old leftovers", "Residuos antiguos"],
        "Gráficos e jogos" => ["Graphics and games", "Gráficos y juegos"],
        "Aplicativos e web" => ["Apps and web", "Aplicaciones y web"],
        "Ferramenta em uso. Feche-a e tente novamente." => [
            "Tool in use. Close it and try again.",
            "Herramienta en uso. Ciérrala e inténtalo de nuevo.",
        ],
        "Feche o Steam antes de limpar." => [
            "Close Steam before cleaning.",
            "Cierra Steam antes de limpiar.",
        ],
        "Navegador aberto. Feche-o antes de limpar." => [
            "Browser open. Close it before cleaning.",
            "Navegador abierto. Ciérralo antes de limpiar.",
        ],
        "Abrir CacheVoid" => ["Open CacheVoid", "Abrir CacheVoid"],
        "Sair do CacheVoid" => ["Exit CacheVoid", "Salir de CacheVoid"],
        "Excluindo e verificando…" => ["Deleting and verifying…", "Eliminando y verificando…"],
        "Falha ao gravar histórico" => ["Could not save history", "Error al guardar historial"],
        "Falha ao ler as proteções" => [
            "Failed to load protections",
            "No se pudieron leer las protecciones",
        ],
        "Pouco espaço livre. Revise os caches." => [
            "Low free space. Review caches.",
            "Poco espacio libre. Revisa las cachés.",
        ],
        _ => return pt,
    };
    pair[usize::from(lang == 2)]
}
pub fn language() -> u8 {
    LANG.load(Ordering::Relaxed)
}
#[macro_export]
macro_rules! localized {
 ($pt:literal,$en:literal,$es:literal $(,$arg:expr)* $(,)?)=>{match $crate::l10n::language(){1=>format!($en $(,$arg)*),2=>format!($es $(,$arg)*),_=>format!($pt $(,$arg)*)}}
}
