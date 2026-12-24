//! Zero-allocation static i18n dictionary supporting English (default), Portuguese, and Spanish.

use macrocopy_core::job::{ConflictPolicy, HashAlgorithm, Language, PostCopyAction, TransferMode};
use macrocopy_core::planner::PlannedAction;
use macrocopy_core::telemetry::TransferPhase;

#[derive(Debug, Clone, Copy)]
pub struct Tr(pub Language);

impl Tr {
    pub fn slogan(self) -> &'static str {
        match self.0 {
            Language::English => "Precision file transfer, refined.",
            Language::Portuguese => "Transferência precisa de arquivos, refinada.",
            Language::Spanish => "Transferencia precisa de archivos, refinada.",
        }
    }

    pub fn transfers_header(self) -> &'static str {
        match self.0 {
            Language::English => "TRANSFERS",
            Language::Portuguese => "TRANSFERÊNCIAS",
            Language::Spanish => "TRANSFERENCIAS",
        }
    }

    pub fn new_btn(self) -> &'static str {
        match self.0 {
            Language::English => "New",
            Language::Portuguese => "Nova",
            Language::Spanish => "Nueva",
        }
    }

    pub fn no_files_added(self) -> &'static str {
        match self.0 {
            Language::English => "No files added",
            Language::Portuguese => "Nenhum arquivo",
            Language::Spanish => "Sin archivos",
        }
    }

    pub fn files_word(self) -> &'static str {
        match self.0 {
            Language::English => "files",
            Language::Portuguese => "arquivos",
            Language::Spanish => "archivos",
        }
    }

    pub fn source(self) -> &'static str {
        match self.0 {
            Language::English => "Source",
            Language::Portuguese => "Origem",
            Language::Spanish => "Origen",
        }
    }

    pub fn target(self) -> &'static str {
        match self.0 {
            Language::English => "Target",
            Language::Portuguese => "Destino",
            Language::Spanish => "Destino",
        }
    }

    pub fn start(self) -> &'static str {
        match self.0 {
            Language::English => "Start",
            Language::Portuguese => "Iniciar",
            Language::Spanish => "Iniciar",
        }
    }

    pub fn pause(self) -> &'static str {
        match self.0 {
            Language::English => "Pause",
            Language::Portuguese => "Pausar",
            Language::Spanish => "Pausar",
        }
    }

    pub fn resume(self) -> &'static str {
        match self.0 {
            Language::English => "Resume",
            Language::Portuguese => "Retomar",
            Language::Spanish => "Reanudar",
        }
    }

    pub fn stop(self) -> &'static str {
        match self.0 {
            Language::English => "Stop",
            Language::Portuguese => "Parar",
            Language::Spanish => "Detener",
        }
    }

    pub fn mode_label(self, mode: TransferMode) -> &'static str {
        match (self.0, mode) {
            (Language::English, TransferMode::Copy) => "Copy",
            (Language::English, TransferMode::Move) => "Move",
            (Language::English, TransferMode::OneWaySyncAdditive) => "Sync (Missing Only)",
            (Language::English, TransferMode::OneWaySyncUpdate) => "Sync (Update Newer)",
            (Language::Portuguese, TransferMode::Copy) => "Copiar",
            (Language::Portuguese, TransferMode::Move) => "Mover",
            (Language::Portuguese, TransferMode::OneWaySyncAdditive) => "Sync (Só Novos)",
            (Language::Portuguese, TransferMode::OneWaySyncUpdate) => "Sync (Atualizar)",
            (Language::Spanish, TransferMode::Copy) => "Copiar",
            (Language::Spanish, TransferMode::Move) => "Mover",
            (Language::Spanish, TransferMode::OneWaySyncAdditive) => "Sync (Solo Nuevos)",
            (Language::Spanish, TransferMode::OneWaySyncUpdate) => "Sync (Actualizar)",
        }
    }

    pub fn conflict_label(self, pol: ConflictPolicy) -> &'static str {
        match (self.0, pol) {
            (Language::English, ConflictPolicy::Ask) => "Ask Each Time",
            (Language::English, ConflictPolicy::Overwrite) => "Overwrite",
            (Language::English, ConflictPolicy::OverwriteIfNewer) => "Overwrite If Newer",
            (Language::English, ConflictPolicy::OverwriteIfDifferentSize) => {
                "Overwrite If Diff Size"
            }
            (Language::English, ConflictPolicy::Skip) => "Skip Existing",
            (Language::English, ConflictPolicy::Rename) => "Auto Rename",
            (Language::Portuguese, ConflictPolicy::Ask) => "Perguntar",
            (Language::Portuguese, ConflictPolicy::Overwrite) => "Sobrescrever",
            (Language::Portuguese, ConflictPolicy::OverwriteIfNewer) => "Se Mais Novo",
            (Language::Portuguese, ConflictPolicy::OverwriteIfDifferentSize) => "Se Tam. Diferente",
            (Language::Portuguese, ConflictPolicy::Skip) => "Pular Existentes",
            (Language::Portuguese, ConflictPolicy::Rename) => "Renomear Auto",
            (Language::Spanish, ConflictPolicy::Ask) => "Preguntar",
            (Language::Spanish, ConflictPolicy::Overwrite) => "Sobrescribir",
            (Language::Spanish, ConflictPolicy::OverwriteIfNewer) => "Si Es Más Nuevo",
            (Language::Spanish, ConflictPolicy::OverwriteIfDifferentSize) => "Si Dif. Tamaño",
            (Language::Spanish, ConflictPolicy::Skip) => "Omitir Existentes",
            (Language::Spanish, ConflictPolicy::Rename) => "Renombrar Auto",
        }
    }

    pub fn hash_label(self, algo: HashAlgorithm) -> &'static str {
        match (self.0, algo) {
            (Language::English, HashAlgorithm::None) => "No Verify",
            (Language::English, HashAlgorithm::Blake3) => "BLAKE3 (Fastest)",
            (Language::English, HashAlgorithm::XxHash3) => "xxHash3 (Ultra-Light)",
            (Language::English, HashAlgorithm::Sha256) => "SHA-256 (Standard)",
            (Language::Portuguese, HashAlgorithm::None) => "Sem Verificação",
            (Language::Portuguese, HashAlgorithm::Blake3) => "BLAKE3 (Mais Rápido)",
            (Language::Portuguese, HashAlgorithm::XxHash3) => "xxHash3 (Ultra-Leve)",
            (Language::Portuguese, HashAlgorithm::Sha256) => "SHA-256 (Padrão)",
            (Language::Spanish, HashAlgorithm::None) => "Sin Verificación",
            (Language::Spanish, HashAlgorithm::Blake3) => "BLAKE3 (Más Rápido)",
            (Language::Spanish, HashAlgorithm::XxHash3) => "xxHash3 (Ultra-Ligero)",
            (Language::Spanish, HashAlgorithm::Sha256) => "SHA-256 (Estándar)",
        }
    }

    pub fn post_action_label(self, act: PostCopyAction) -> &'static str {
        match (self.0, act) {
            (Language::English, PostCopyAction::None) => "Do Nothing",
            (Language::English, PostCopyAction::PlaySound) => "Play Sound",
            (Language::English, PostCopyAction::CloseApp) => "Close Macrocopy",
            (Language::English, PostCopyAction::Sleep) => "Sleep PC",
            (Language::English, PostCopyAction::Shutdown) => "Shutdown PC",
            (Language::Portuguese, PostCopyAction::None) => "Não Fazer Nada",
            (Language::Portuguese, PostCopyAction::PlaySound) => "Tocar Som",
            (Language::Portuguese, PostCopyAction::CloseApp) => "Fechar Macrocopy",
            (Language::Portuguese, PostCopyAction::Sleep) => "Suspender PC",
            (Language::Portuguese, PostCopyAction::Shutdown) => "Desligar PC",
            (Language::Spanish, PostCopyAction::None) => "No Hacer Nada",
            (Language::Spanish, PostCopyAction::PlaySound) => "Reproducir Sonido",
            (Language::Spanish, PostCopyAction::CloseApp) => "Cerrar Macrocopy",
            (Language::Spanish, PostCopyAction::Sleep) => "Suspender PC",
            (Language::Spanish, PostCopyAction::Shutdown) => "Apagar PC",
        }
    }

    pub fn phase_label(self, phase: TransferPhase) -> &'static str {
        match (self.0, phase) {
            (Language::English, TransferPhase::Idle) => "Ready",
            (Language::English, TransferPhase::Queued) => "Queued",
            (Language::English, TransferPhase::Scanning) => "Scanning Sources",
            (Language::English, TransferPhase::Running) => "Transferring",
            (Language::English, TransferPhase::Verifying) => "Verifying Integrity",
            (Language::English, TransferPhase::Paused) => "Paused",
            (Language::English, TransferPhase::AwaitingConflict) => "Awaiting Conflict",
            (Language::English, TransferPhase::Completed) => "Completed & Verified",
            (Language::English, TransferPhase::CompletedWithErrors) => "Completed With Errors",
            (Language::English, TransferPhase::Cancelled) => "Cancelled",
            (Language::Portuguese, TransferPhase::Idle) => "Pronto",
            (Language::Portuguese, TransferPhase::Queued) => "Na Fila",
            (Language::Portuguese, TransferPhase::Scanning) => "Escaneando",
            (Language::Portuguese, TransferPhase::Running) => "Transferindo",
            (Language::Portuguese, TransferPhase::Verifying) => "Verificando Integridade",
            (Language::Portuguese, TransferPhase::Paused) => "Pausado",
            (Language::Portuguese, TransferPhase::AwaitingConflict) => "Aguardando Conflito",
            (Language::Portuguese, TransferPhase::Completed) => "Concluído e Verificado",
            (Language::Portuguese, TransferPhase::CompletedWithErrors) => "Concluído com Erros",
            (Language::Portuguese, TransferPhase::Cancelled) => "Cancelado",
            (Language::Spanish, TransferPhase::Idle) => "Listo",
            (Language::Spanish, TransferPhase::Queued) => "En Cola",
            (Language::Spanish, TransferPhase::Scanning) => "Escaneando",
            (Language::Spanish, TransferPhase::Running) => "Transfiriendo",
            (Language::Spanish, TransferPhase::Verifying) => "Verificando Integridad",
            (Language::Spanish, TransferPhase::Paused) => "Pausado",
            (Language::Spanish, TransferPhase::AwaitingConflict) => "Esperando Conflicto",
            (Language::Spanish, TransferPhase::Completed) => "Completado y Verificado",
            (Language::Spanish, TransferPhase::CompletedWithErrors) => "Completado con Errores",
            (Language::Spanish, TransferPhase::Cancelled) => "Cancelado",
        }
    }

    pub fn planned_action_label(self, action: &PlannedAction) -> &'static str {
        match (self.0, action) {
            (Language::English, PlannedAction::Copy) => "Copy",
            (Language::English, PlannedAction::Move) => "Move",
            (Language::English, PlannedAction::UpdateNewer) => "Update",
            (Language::English, PlannedAction::Overwrite) => "Overwrite",
            (Language::English, PlannedAction::SkipExisting) => "Skip (Exists)",
            (Language::English, PlannedAction::Rename(_)) => "Auto-Rename",
            (Language::English, PlannedAction::Conflict) => "Conflict",
            (Language::Portuguese, PlannedAction::Copy) => "Copiar",
            (Language::Portuguese, PlannedAction::Move) => "Mover",
            (Language::Portuguese, PlannedAction::UpdateNewer) => "Atualizar",
            (Language::Portuguese, PlannedAction::Overwrite) => "Sobrescrever",
            (Language::Portuguese, PlannedAction::SkipExisting) => "Pular (Existe)",
            (Language::Portuguese, PlannedAction::Rename(_)) => "Renomear",
            (Language::Portuguese, PlannedAction::Conflict) => "Conflito",
            (Language::Spanish, PlannedAction::Copy) => "Copiar",
            (Language::Spanish, PlannedAction::Move) => "Mover",
            (Language::Spanish, PlannedAction::UpdateNewer) => "Actualizar",
            (Language::Spanish, PlannedAction::Overwrite) => "Sobrescribir",
            (Language::Spanish, PlannedAction::SkipExisting) => "Omitir (Existe)",
            (Language::Spanish, PlannedAction::Rename(_)) => "Renombrar",
            (Language::Spanish, PlannedAction::Conflict) => "Conflicto",
        }
    }

    pub fn tab_file_list(self) -> &'static str {
        match self.0 {
            Language::English => "File list",
            Language::Portuguese => "Arquivos",
            Language::Spanish => "Archivos",
        }
    }

    pub fn tab_activity(self) -> &'static str {
        match self.0 {
            Language::English => "Activity & Graph",
            Language::Portuguese => "Atividade e Gráfico",
            Language::Spanish => "Actividad y Gráfico",
        }
    }

    pub fn tab_target(self) -> &'static str {
        match self.0 {
            Language::English => "Target",
            Language::Portuguese => "Destino",
            Language::Spanish => "Destino",
        }
    }

    pub fn tab_options(self) -> &'static str {
        match self.0 {
            Language::English => "Job Options",
            Language::Portuguese => "Opções da Fila",
            Language::Spanish => "Opciones",
        }
    }

    pub fn section_transfer(self) -> &'static str {
        match self.0 {
            Language::English => "File Transfer",
            Language::Portuguese => "Transferência",
            Language::Spanish => "Transferencia",
        }
    }

    pub fn section_fast_delete(self) -> &'static str {
        match self.0 {
            Language::English => "FastDelete",
            Language::Portuguese => "FastDelete",
            Language::Spanish => "FastDelete",
        }
    }

    pub fn section_formatter(self) -> &'static str {
        match self.0 {
            Language::English => "Disk Formatter",
            Language::Portuguese => "Formatador",
            Language::Spanish => "Formateador",
        }
    }

    pub fn section_fatsorter(self) -> &'static str {
        match self.0 {
            Language::English => "FATSorter",
            Language::Portuguese => "FATSorter",
            Language::Spanish => "FATSorter",
        }
    }

    pub fn section_checksums(self) -> &'static str {
        match self.0 {
            Language::English => "Checksums",
            Language::Portuguese => "Checksums",
            Language::Spanish => "Checksums",
        }
    }

    pub fn section_flasher(self) -> &'static str {
        match self.0 {
            Language::English => "Image Flasher",
            Language::Portuguese => "Gravar Imagem",
            Language::Spanish => "Grabar Imagen",
        }
    }

    pub fn section_flash_test(self) -> &'static str {
        match self.0 {
            Language::English => "Flash Tester",
            Language::Portuguese => "Testar SD/USB",
            Language::Spanish => "Probar SD/USB",
        }
    }

    pub fn section_benchmark(self) -> &'static str {
        match self.0 {
            Language::English => "Benchmark",
            Language::Portuguese => "Benchmark",
            Language::Spanish => "Benchmark",
        }
    }

    pub fn reload(self) -> &'static str {
        match self.0 {
            Language::English => "Reload",
            Language::Portuguese => "Recarregar",
            Language::Spanish => "Recargar",
        }
    }

    pub fn filter_all(self) -> &'static str {
        match self.0 {
            Language::English => "All",
            Language::Portuguese => "Todos",
            Language::Spanish => "Todos",
        }
    }

    pub fn filter_queued(self) -> &'static str {
        match self.0 {
            Language::English => "Queued",
            Language::Portuguese => "Na Fila",
            Language::Spanish => "En Cola",
        }
    }

    pub fn filter_conflicts(self) -> &'static str {
        match self.0 {
            Language::English => "Conflicts",
            Language::Portuguese => "Conflitos",
            Language::Spanish => "Conflictos",
        }
    }

    pub fn filter_errors(self) -> &'static str {
        match self.0 {
            Language::English => "Errors",
            Language::Portuguese => "Erros",
            Language::Spanish => "Errores",
        }
    }

    pub fn filter_skipped(self) -> &'static str {
        match self.0 {
            Language::English => "Skipped",
            Language::Portuguese => "Pulados",
            Language::Spanish => "Omitidos",
        }
    }

    pub fn filter_done(self) -> &'static str {
        match self.0 {
            Language::English => "Done",
            Language::Portuguese => "Concluídos",
            Language::Spanish => "Completados",
        }
    }

    pub fn check_all(self) -> &'static str {
        match self.0 {
            Language::English => "Check All",
            Language::Portuguese => "Marcar Todos",
            Language::Spanish => "Marcar Todos",
        }
    }

    pub fn uncheck_all(self) -> &'static str {
        match self.0 {
            Language::English => "Uncheck All",
            Language::Portuguese => "Desmarcar",
            Language::Spanish => "Desmarcar",
        }
    }

    pub fn clear(self) -> &'static str {
        match self.0 {
            Language::English => "Clear",
            Language::Portuguese => "Limpar",
            Language::Spanish => "Limpiar",
        }
    }

    pub fn retry(self) -> &'static str {
        match self.0 {
            Language::English => "Retry",
            Language::Portuguese => "Tentar Novamente",
            Language::Spanish => "Reintentar",
        }
    }

    pub fn drag_files_here(self) -> &'static str {
        match self.0 {
            Language::English => "Drag files or folders here",
            Language::Portuguese => "Arraste arquivos ou pastas aqui",
            Language::Spanish => "Arrastra archivos o carpetas aquí",
        }
    }

    pub fn drag_files_sub(self) -> &'static str {
        match self.0 {
            Language::English => "Or click here / Source to browse and add files",
            Language::Portuguese => "Ou clique aqui / Origem para navegar e adicionar arquivos",
            Language::Spanish => "O haz clic aquí / Origen para explorar y añadir archivos",
        }
    }

    pub fn col_file(self) -> &'static str {
        match self.0 {
            Language::English => "File",
            Language::Portuguese => "Arquivo",
            Language::Spanish => "Archivo",
        }
    }

    pub fn col_name(self) -> &'static str {
        match self.0 {
            Language::English => "Name",
            Language::Portuguese => "Nome",
            Language::Spanish => "Nombre",
        }
    }

    pub fn col_type(self) -> &'static str {
        match self.0 {
            Language::English => "Type",
            Language::Portuguese => "Tipo",
            Language::Spanish => "Tipo",
        }
    }

    pub fn col_size(self) -> &'static str {
        match self.0 {
            Language::English => "Size",
            Language::Portuguese => "Tamanho",
            Language::Spanish => "Tamaño",
        }
    }

    pub fn col_modified(self) -> &'static str {
        match self.0 {
            Language::English => "Modified",
            Language::Portuguese => "Modificado",
            Language::Spanish => "Modificado",
        }
    }

    pub fn col_action(self) -> &'static str {
        match self.0 {
            Language::English => "Action",
            Language::Portuguese => "Ação",
            Language::Spanish => "Acción",
        }
    }

    pub fn col_status(self) -> &'static str {
        match self.0 {
            Language::English => "Status / Checksum",
            Language::Portuguese => "Status / Hash",
            Language::Spanish => "Estado / Hash",
        }
    }

    pub fn add_source_title(self) -> &'static str {
        match self.0 {
            Language::English => "Add Source Files & Folders",
            Language::Portuguese => "Adicionar Arquivos e Pastas de Origem",
            Language::Spanish => "Añadir Archivos y Carpetas de Origen",
        }
    }

    pub fn choose_target_title(self) -> &'static str {
        match self.0 {
            Language::English => "Choose Destination Folder",
            Language::Portuguese => "Escolher Pasta de Destino",
            Language::Spanish => "Elegir Carpeta de Destino",
        }
    }

    pub fn new_folder_btn(self) -> &'static str {
        match self.0 {
            Language::English => "+ New Folder",
            Language::Portuguese => "+ Nova Pasta",
            Language::Spanish => "+ Nueva Carpeta",
        }
    }

    pub fn set_target_btn(self) -> &'static str {
        match self.0 {
            Language::English => "Set Target Folder",
            Language::Portuguese => "Definir Destino",
            Language::Spanish => "Establecer Destino",
        }
    }

    pub fn cancel(self) -> &'static str {
        match self.0 {
            Language::English => "Cancel",
            Language::Portuguese => "Cancelar",
            Language::Spanish => "Cancelar",
        }
    }

    pub fn close(self) -> &'static str {
        match self.0 {
            Language::English => "Close",
            Language::Portuguese => "Fechar",
            Language::Spanish => "Cerrar",
        }
    }

    pub fn paste(self) -> &'static str {
        match self.0 {
            Language::English => "Paste",
            Language::Portuguese => "Colar",
            Language::Spanish => "Pegar",
        }
    }

    pub fn hidden(self) -> &'static str {
        match self.0 {
            Language::English => "Hidden",
            Language::Portuguese => "Ocultos",
            Language::Spanish => "Ocultos",
        }
    }

    pub fn select_all(self) -> &'static str {
        match self.0 {
            Language::English => "Select All",
            Language::Portuguese => "Selecionar Todos",
            Language::Spanish => "Seleccionar Todos",
        }
    }

    pub fn clear_all(self) -> &'static str {
        match self.0 {
            Language::English => "Clear All",
            Language::Portuguese => "Limpar Seleção",
            Language::Spanish => "Limpiar",
        }
    }

    pub fn quick_access(self) -> &'static str {
        match self.0 {
            Language::English => "QUICK ACCESS",
            Language::Portuguese => "ACESSO RÁPIDO",
            Language::Spanish => "ACCESO RÁPIDO",
        }
    }

    pub fn drives_section(self) -> &'static str {
        if cfg!(target_os = "windows") {
            match self.0 {
                Language::English => "DRIVES",
                Language::Portuguese => "UNIDADES",
                Language::Spanish => "UNIDADES",
            }
        } else {
            match self.0 {
                Language::English => "VOLUMES",
                Language::Portuguese => "VOLUMES",
                Language::Spanish => "VOLÚMENES",
            }
        }
    }

    pub fn settings_title(self) -> &'static str {
        match self.0 {
            Language::English => "Application Settings",
            Language::Portuguese => "Configurações da Aplicação",
            Language::Spanish => "Configuración de la Aplicación",
        }
    }

    pub fn settings_subtitle(self) -> &'static str {
        match self.0 {
            Language::English => "Global preferences & defaults saved in portable macrocopy.toml",
            Language::Portuguese => {
                "Preferências globais e padrões salvos no macrocopy.toml portátil"
            }
            Language::Spanish => "Preferencias globales y valores por defecto en macrocopy.toml",
        }
    }

    pub fn language_label(self) -> &'static str {
        match self.0 {
            Language::English => "Language",
            Language::Portuguese => "Idioma",
            Language::Spanish => "Idioma",
        }
    }

    pub fn theme_label(self) -> &'static str {
        match self.0 {
            Language::English => "Theme",
            Language::Portuguese => "Tema",
            Language::Spanish => "Tema",
        }
    }

    pub fn explorer_label(self) -> &'static str {
        match self.0 {
            Language::English => "File Explorer",
            Language::Portuguese => "Explorador de Arquivos",
            Language::Spanish => "Explorador de Archivos",
        }
    }

    pub fn show_hidden_desc(self) -> &'static str {
        match self.0 {
            Language::English => "Show hidden files and folders by default",
            Language::Portuguese => "Mostrar arquivos e pastas ocultos por padrão",
            Language::Spanish => "Mostrar archivos y carpetas ocultos por defecto",
        }
    }

    pub fn defaults_label(self) -> &'static str {
        match self.0 {
            Language::English => "Default Transfer Engine",
            Language::Portuguese => "Motor Padrão (Novas Filas)",
            Language::Spanish => "Motor por Defecto (Nuevas Colas)",
        }
    }

    pub fn buffer_label(self) -> &'static str {
        match self.0 {
            Language::English => "Pipeline Buffer Size",
            Language::Portuguese => "Tamanho do Buffer",
            Language::Spanish => "Tamaño del Búfer",
        }
    }

    pub fn safety_label(self) -> &'static str {
        match self.0 {
            Language::English => "Safety & Metadata",
            Language::Portuguese => "Segurança e Metadados",
            Language::Spanish => "Seguridad y Metadatos",
        }
    }

    pub fn atomic_part_desc(self) -> &'static str {
        match self.0 {
            Language::English => "Atomic temporary `.macrocopy.part` write before final rename",
            Language::Portuguese => {
                "Escrita atômica temporária `.macrocopy.part` antes de renomear"
            }
            Language::Spanish => "Escritura atómica temporal `.macrocopy.part` antes de renombrar",
        }
    }

    pub fn preserve_mtime_desc(self) -> &'static str {
        match self.0 {
            Language::English => "Preserve original file modification timestamps",
            Language::Portuguese => "Preservar datas originais de modificação dos arquivos",
            Language::Spanish => "Conservar fechas originales de modificación de archivos",
        }
    }

    pub fn about_desc(self) -> &'static str {
        match self.0 {
            Language::English => {
                "Free, portable, cross-platform file transfer & one-way sync manager engineered in Rust and GPUI. Built for high-throughput disk I/O, on-the-fly BLAKE3/xxHash3/SHA-256 verification, and consistent Explorer-free file browsing across Windows, Linux, and macOS."
            }
            Language::Portuguese => {
                "Gerenciador livre, portátil e multiplataforma de cópia, movimentação e sincronização unidirecional em Rust e GPUI. Projetado para alto desempenho de disco, verificação BLAKE3/xxHash3/SHA-256 em tempo real e navegação de arquivos independente no Windows, Linux e macOS."
            }
            Language::Spanish => {
                "Gestor libre, portátil y multiplataforma de copia, movimiento y sincronización unidireccional en Rust y GPUI. Diseñado para máximo rendimiento de disco, verificación BLAKE3/xxHash3/SHA-256 en tiempo real y navegación de archivos independiente en Windows, Linux y macOS."
            }
        }
    }

    pub fn change_target(self) -> &'static str {
        match self.0 {
            Language::English => "Change Target...",
            Language::Portuguese => "Alterar Destino...",
            Language::Spanish => "Cambiar Destino...",
        }
    }
}
