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
        "Gerenciador de inicialização" => ["Startup manager", "Gestor de inicio"],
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
        "Atualizações" => ["Updates", "Actualizaciones"],
        "Selecionar tudo" => ["Select all", "Seleccionar todo"],
        "Inclui revisão manual. Marque shaders individualmente para evitar recompilações." => [
            "Includes manual review items. Select shaders individually to avoid recompilation.",
            "Incluye la revisión manual. Marca shaders por separado para evitar recompilaciones.",
        ],
        "Desmarcar itens" => ["Deselect items", "Desmarcar elementos"],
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
        "Histórico" => ["History", "Historial"],
        "Operação interrompida" => ["Operation interrupted", "Operación interrumpida"],
        "Proteger" => ["Protect", "Proteger"],
        "Outros" => ["Others", "Otros"],
        "Ajustes" => ["Settings", "Ajustes"],
        "Configurações salvas" => ["Settings saved", "Ajustes guardados"],
        "Nenhum item disponível neste perfil." => [
            "No items available for this profile.",
            "No hay elementos para este perfil.",
        ],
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
        "Cancelar" => ["Cancel", "Cancelar"],
        "Rápida" => ["Quick", "Rápida"],
        "Padrão" => ["Standard", "Estándar"],
        "Profunda" => ["Deep", "Profunda"],
        "Personalizada" => ["Custom", "Personalizada"],
        "Temporários recentes" => ["Recent temporary files", "Temporales recientes"],
        "Temporários" => ["Temporary files", "Temporales"],
        "Resíduos antigos" => ["Old leftovers", "Residuos antiguos"],
        "Shaders · individual" => ["Shaders · individual", "Shaders · individual"],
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
