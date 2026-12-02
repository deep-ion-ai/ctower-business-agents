//! Código usado pela análise (#434): o resultado da atualização dos clones feita
//! pelo app ao iniciar a sessão do agente numa análise nova.
//!
//! Fica no estado da análise, para a evidência ter o commit de referência e para
//! se saber se o código foi atualizado. Guarda só o rótulo do repositório, a
//! situação, os commits e a mensagem mostrada ao analista; nunca a pasta local
//! nem credenciais.

use serde::{Deserialize, Serialize};

use crate::analise::Analise;

/// Resultado da atualização do código ao iniciar a sessão.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodigoDaSessao {
    pub instante_ms: u64,
    pub repositorios: Vec<CodigoUsado>,
}

/// Um repositório de código na sessão.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodigoUsado {
    /// Rótulo do repositório (`GitHub dono/repo`).
    pub repositorio: String,
    /// Situação (`atualizado`, `em-dia`, `alteracoes-locais`, `divergente`,
    /// `outra-branch`, `sem-clone`, `falhou`, `tempo-esgotado`, `outra-sessao`,
    /// `pulado`).
    pub situacao: String,
    /// A pasta avançou nesta sessão.
    pub atualizado: bool,
    /// Commit que a análise usa.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Commit da pasta antes da atualização (só quando avançou).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anterior: Option<String>,
    /// A linha mostrada ao analista.
    pub mensagem: String,
}

impl Analise {
    /// Registra o código usado pela sessão iniciada agora. Substitui o registro
    /// anterior (a atualização só acontece no início de uma análise nova).
    pub fn registrar_codigo_da_sessao(&mut self, codigo: CodigoDaSessao) {
        self.codigo_da_sessao = Some(codigo);
    }
}
