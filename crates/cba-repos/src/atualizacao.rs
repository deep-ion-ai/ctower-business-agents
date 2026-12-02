//! Atualização do código ao iniciar uma sessão do agente (#434).
//!
//! [`atualizar_para_sessao`] busca o remoto e avança a branch cadastrada do clone
//! **só por fast-forward**, com a mesma regra do [`crate::escrita::atualizar_clone`]
//! (#277), mas pensada para a sessão:
//!
//! - **nada é alterado** fora do caso simples: clone noutra branch, com
//!   alterações locais em arquivos rastreados ou com a branch divergente do remoto
//!   fica como está, e o resultado diz o motivo;
//! - as conferências locais (branch do checkout e alterações) vêm **antes** da
//!   rede: sem rede, o motivo local ainda aparece;
//! - o `fetch` tem prazo próprio (o app usa [`PRAZO_SESSAO`]); estourou, a sessão
//!   segue com o código como está;
//! - **nunca falha**: o resultado sempre traz a situação, o commit em uso (antes e
//!   depois, com a data) e uma mensagem em pt-BR para a tela, sem o token;
//! - o analista pode **pular**: a marca `pular` é conferida antes do merge (o
//!   `fetch` sozinho só mexe nas referências remotas, não na pasta).
//!
//! O token fica só no ambiente do `git` filho (o credential helper de
//! [`crate::clone`]), como no clone.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::clone::explicar;
use crate::escrita::{ErroEscrita, Git};
use crate::process::{self, RunError};
use crate::{RepositorioCodigo, Secret};

/// Prazo do `fetch` de cada repositório ao iniciar uma sessão.
pub const PRAZO_SESSAO: Duration = Duration::from_secs(30);

/// Arquivos alterados citados no resultado (o total vai na contagem).
const MAX_ARQUIVOS: usize = 20;

/// Como terminou a atualização de um repositório.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SituacaoCodigo {
    /// A pasta avançou por fast-forward.
    Atualizado,
    /// O clone já estava em dia (ou à frente) com o remoto.
    EmDia,
    /// Arquivos rastreados alterados no clone: nada mudou.
    AlteracoesLocais,
    /// A branch do clone e a do remoto têm commits que a outra não tem.
    Divergente,
    /// O clone está noutra branch (ou fora de branch): nada mudou.
    OutraBranch,
    /// A pasta do clone não existe ou não é clone do repositório.
    SemClone,
    /// Sem rede, sem acesso ou outro erro do git.
    Falhou,
    /// O `fetch` passou do prazo.
    TempoEsgotado,
    /// Outra sessão do agente está usando o mesmo código.
    OutraSessao,
    /// O analista pulou a atualização.
    Pulado,
}

impl SituacaoCodigo {
    /// A pasta mudou.
    pub fn atualizou(self) -> bool {
        self == SituacaoCodigo::Atualizado
    }

    /// Precisa de atenção do analista (a tela mostra como aviso).
    pub fn aviso(self) -> bool {
        !matches!(self, SituacaoCodigo::Atualizado | SituacaoCodigo::EmDia)
    }
}

/// Um commit em uso na pasta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitUsado {
    /// Hash completo.
    pub sha: String,
    /// Data do commit (`AAAA-MM-DD`), se o git a deu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}

impl CommitUsado {
    /// Os 7 primeiros caracteres do hash.
    pub fn curto(&self) -> &str {
        self.sha.get(..7).unwrap_or(&self.sha)
    }
}

/// Resultado da atualização de um repositório ao iniciar uma sessão.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodigoNaSessao {
    /// Rótulo do repositório (`GitHub dono/repo`).
    pub repositorio: String,
    pub pasta: PathBuf,
    pub situacao: SituacaoCodigo,
    /// Branch cadastrada (ou a padrão do remoto, quando resolvida).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Commit da pasta antes da atualização.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub antes: Option<CommitUsado>,
    /// Commit que a sessão usa (depois da atualização; igual a `antes` quando
    /// nada mudou).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depois: Option<CommitUsado>,
    /// Commits que entraram na pasta.
    #[serde(default)]
    pub commits_novos: u32,
    /// Arquivos com alteração local (até [`MAX_ARQUIVOS`]) e o total.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arquivos: Vec<String>,
    #[serde(default)]
    pub total_arquivos: usize,
    /// Detalhe técnico do motivo (sem o token).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detalhe: Option<String>,
    /// Linha para a tela, em pt-BR.
    pub mensagem: String,
}

impl CodigoNaSessao {
    fn novo(repo: &RepositorioCodigo, pasta: &Path, situacao: SituacaoCodigo) -> Self {
        CodigoNaSessao {
            repositorio: repo.rotulo(),
            pasta: pasta.to_path_buf(),
            situacao,
            branch: None,
            antes: None,
            depois: None,
            commits_novos: 0,
            arquivos: Vec::new(),
            total_arquivos: 0,
            detalhe: None,
            mensagem: String::new(),
        }
    }

    /// Fecha o resultado: o commit em uso e a mensagem da tela.
    fn concluir(mut self, situacao: SituacaoCodigo) -> Self {
        self.situacao = situacao;
        if self.depois.is_none() {
            self.depois = self.antes.clone();
        }
        self.mensagem = mensagem(&self);
        self
    }

    /// Resultado sem rodar a atualização (outra sessão ativa, analista pulou),
    /// com o commit atual da pasta, se der para lê-lo.
    pub fn sem_atualizar(
        git: &Path,
        repo: &RepositorioCodigo,
        pasta: &Path,
        situacao: SituacaoCodigo,
    ) -> Self {
        let mut r = CodigoNaSessao::novo(repo, pasta, situacao);
        if let Ok((g, _)) = Git::abrir(git, repo, pasta, None) {
            r.antes = commit_da_head(&g);
        }
        r.concluir(situacao)
    }
}

/// Data no formato da tela (`dd/mm/aaaa`).
fn data_br(data: &str) -> String {
    let mut p = data.split('-');
    match (p.next(), p.next(), p.next()) {
        (Some(a), Some(m), Some(d)) => format!("{d}/{m}/{a}"),
        _ => data.to_string(),
    }
}

fn plural(n: usize, um: &str, varios: &str) -> String {
    if n == 1 {
        format!("1 {um}")
    } else {
        format!("{n} {varios}")
    }
}

/// "o commit abc1234 de 02/12/2026" (ou só o hash, sem a data).
fn commit_em_uso(r: &CodigoNaSessao) -> String {
    match &r.depois {
        Some(c) => match &c.data {
            Some(d) => format!("o commit {} de {}", c.curto(), data_br(d)),
            None => format!("o commit {}", c.curto()),
        },
        None => "o código como está na pasta".into(),
    }
}

/// A linha que a tela mostra para o resultado.
fn mensagem(r: &CodigoNaSessao) -> String {
    let branch = r.branch.as_deref().unwrap_or("cadastrada");
    match r.situacao {
        SituacaoCodigo::Atualizado => {
            let de = r.antes.as_ref().map(CommitUsado::curto).unwrap_or("?");
            let para = r.depois.as_ref().map(CommitUsado::curto).unwrap_or("?");
            format!(
                "Código atualizado: {} ({de} → {para})",
                plural(r.commits_novos as usize, "commit novo", "commits novos")
            )
        }
        SituacaoCodigo::EmDia => "Código já estava atualizado".into(),
        SituacaoCodigo::AlteracoesLocais => format!(
            "O código não foi atualizado: há alterações locais em {}",
            plural(r.total_arquivos, "arquivo", "arquivos")
        ),
        SituacaoCodigo::Divergente => format!(
            "O código não foi atualizado: a branch {branch} do clone divergiu da do remoto; \
             a análise usa {}",
            commit_em_uso(r)
        ),
        SituacaoCodigo::OutraBranch => match r.detalhe.as_deref() {
            Some(atual) => format!(
                "O código não foi atualizado: o clone está na branch {atual}, e não na \
                 {branch}"
            ),
            None => format!("O código não foi atualizado: o clone não está na branch {branch}"),
        },
        SituacaoCodigo::SemClone => {
            "O código não foi atualizado: a pasta do clone não foi encontrada".into()
        }
        SituacaoCodigo::Falhou => format!(
            "Não foi possível atualizar o código; a análise usa {}",
            commit_em_uso(r)
        ),
        SituacaoCodigo::TempoEsgotado => format!(
            "A atualização do código passou do tempo limite; a análise usa {}",
            commit_em_uso(r)
        ),
        SituacaoCodigo::OutraSessao => format!(
            "O código não foi atualizado: outra sessão do agente está usando este código; \
             a análise usa {}",
            commit_em_uso(r)
        ),
        SituacaoCodigo::Pulado => format!(
            "Atualização do código pulada; a análise usa {}",
            commit_em_uso(r)
        ),
    }
}

fn commit_da_head(g: &Git<'_>) -> Option<CommitUsado> {
    let s = g.tentar(&["log", "-1", "--format=%H %cs", "HEAD"]).ok()??;
    let (sha, data) = match s.split_once(' ') {
        Some((sha, data)) => (sha, Some(data.trim().to_string())),
        None => (s.as_str(), None),
    };
    (!sha.is_empty()).then(|| CommitUsado {
        sha: sha.to_string(),
        data: data.filter(|d| !d.is_empty()),
    })
}

/// Busca o remoto com `prazo`. `Err(true)` = estourou o prazo.
fn buscar(g: &Git<'_>, remoto: &str, prazo: Duration) -> Result<(), (bool, String)> {
    let refspec = format!("+refs/heads/*:refs/remotes/{remoto}/*");
    let mut c = g.comando(true);
    c.args(["fetch", "--prune", "--no-tags", "--quiet", remoto, &refspec]);
    match process::run(c, prazo) {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err((
            false,
            explicar(&String::from_utf8_lossy(&o.stderr), g.token),
        )),
        Err(RunError::Timeout(d)) => {
            Err((true, format!("o git não terminou em {} s", d.as_secs())))
        }
        Err(RunError::NotFound) => Err((false, ErroEscrita::SemFerramenta("git").to_string())),
        Err(e) => Err((false, process::cite(&e.to_string(), g.token))),
    }
}

/// Atualiza o clone de `repo` em `pasta` para uma sessão nova (veja o módulo).
/// `prazo` vale para cada operação de rede; `pular` é conferido antes de mexer
/// na pasta.
pub fn atualizar_para_sessao(
    git: &Path,
    repo: &RepositorioCodigo,
    pasta: &Path,
    token: Option<&Secret>,
    prazo: Duration,
    pular: &AtomicBool,
) -> CodigoNaSessao {
    let mut r = CodigoNaSessao::novo(repo, pasta, SituacaoCodigo::Falhou);
    let (mut g, remoto) = match Git::abrir(git, repo, pasta, token) {
        Ok(x) => x,
        Err(e) => {
            r.detalhe = Some(e.to_string());
            let situacao = if matches!(e, ErroEscrita::Invalido(_)) {
                SituacaoCodigo::SemClone
            } else {
                SituacaoCodigo::Falhou
            };
            return r.concluir(situacao);
        }
    };
    g.prazo_rede = prazo;
    r.pasta = g.raiz.clone();
    r.antes = commit_da_head(&g);
    match passos(&g, &remoto, repo, &mut r, pular) {
        Ok(situacao) => r.concluir(situacao),
        Err(e) => {
            r.detalhe = Some(e.to_string());
            r.concluir(SituacaoCodigo::Falhou)
        }
    }
}

/// A branch do checkout (`None` fora de branch).
fn branch_atual(g: &Git<'_>) -> Result<Option<String>, ErroEscrita> {
    Ok(g.tentar(&["symbolic-ref", "--quiet", "--short", "HEAD"])?
        .filter(|b| !b.is_empty()))
}

/// Confere se o checkout está na `base`; senão, preenche o motivo.
fn na_base(atual: &Option<String>, base: &str, r: &mut CodigoNaSessao) -> bool {
    if atual.as_deref() == Some(base) {
        return true;
    }
    r.detalhe = atual.clone();
    false
}

fn sujos(g: &Git<'_>, r: &mut CodigoNaSessao) -> Result<bool, ErroEscrita> {
    let arquivos = g.alterados(true)?;
    Ok(marcar_sujos(arquivos, r))
}

fn marcar_sujos(arquivos: Vec<String>, r: &mut CodigoNaSessao) -> bool {
    if arquivos.is_empty() {
        return false;
    }
    r.total_arquivos = arquivos.len();
    r.arquivos = arquivos.into_iter().take(MAX_ARQUIVOS).collect();
    true
}

fn passos(
    g: &Git<'_>,
    remoto: &str,
    repo: &RepositorioCodigo,
    r: &mut CodigoNaSessao,
    pular: &AtomicBool,
) -> Result<SituacaoCodigo, ErroEscrita> {
    let atual = branch_atual(g)?;
    // A branch do cadastro ou, sem ela, a padrão já conhecida localmente.
    let mut base = Some(repo.branch.trim())
        .filter(|b| !b.is_empty())
        .map(str::to_string)
        .or_else(|| {
            let prefixo = format!("{remoto}/");
            g.tentar(&[
                "symbolic-ref",
                "--quiet",
                "--short",
                &format!("refs/remotes/{remoto}/HEAD"),
            ])
            .ok()
            .flatten()
            .and_then(|s| s.strip_prefix(&prefixo).map(str::to_string))
            .filter(|b| !b.is_empty())
        });
    r.branch = base.clone();

    // Conferências locais, antes da rede.
    if let Some(b) = &base
        && !na_base(&atual, b, r)
    {
        return Ok(SituacaoCodigo::OutraBranch);
    }
    if sujos(g, r)? {
        return Ok(SituacaoCodigo::AlteracoesLocais);
    }
    if pular.load(Ordering::SeqCst) {
        return Ok(SituacaoCodigo::Pulado);
    }

    if let Err((estourou, detalhe)) = buscar(g, remoto, g.prazo_rede) {
        r.detalhe = Some(detalhe);
        return Ok(if estourou {
            SituacaoCodigo::TempoEsgotado
        } else {
            SituacaoCodigo::Falhou
        });
    }

    let base = match base.take() {
        Some(b) => b,
        None => {
            let b = g.resolver_base(remoto, None)?;
            r.branch = Some(b.clone());
            if !na_base(&atual, &b, r) {
                return Ok(SituacaoCodigo::OutraBranch);
            }
            b
        }
    };
    let remoto_sha = g.ponta_da_base(remoto, &base)?;
    let Some(local) = g.commit_de("HEAD")? else {
        return Err(ErroEscrita::Falhou("o clone não tem commit na HEAD".into()));
    };
    if g.ancestral(&remoto_sha, &local)? {
        return Ok(SituacaoCodigo::EmDia);
    }
    if !g.ancestral(&local, &remoto_sha)? {
        return Ok(SituacaoCodigo::Divergente);
    }
    if pular.load(Ordering::SeqCst) {
        return Ok(SituacaoCodigo::Pulado);
    }
    let novos = g
        .local(&["rev-list", "--count", &format!("{local}..{remoto_sha}")])?
        .trim()
        .parse()
        .unwrap_or(0);
    let args = ["merge", "--ff-only", "--quiet", remoto_sha.as_str()];
    let mut c = g.comando(false);
    c.args(args);
    let o = g.executar(c, Duration::from_secs(120))?;
    if !o.status.success() {
        let stderr = String::from_utf8_lossy(&o.stderr);
        // "untracked working tree files would be overwritten": a lista vem em linhas
        // com tabulação; o merge não mexeu em nada.
        if stderr.contains("would be overwritten") {
            let arquivos = stderr
                .lines()
                .filter(|l| l.starts_with('\t'))
                .map(|l| l.trim().to_string())
                .collect();
            marcar_sujos(arquivos, r);
            return Ok(SituacaoCodigo::AlteracoesLocais);
        }
        return Err(g.erro_local(&args, &o));
    }
    r.commits_novos = novos;
    r.depois = commit_da_head(g);
    Ok(SituacaoCodigo::Atualizado)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::ForgeKind;
    use crate::demanda::falsas::script;
    use std::process::Command;

    const TOKEN: &str = "ghp-segredo-nao-pode-vazar";

    /// git real sem a configuração global do analista.
    fn git(dir: &Path, args: &[&str]) -> String {
        let o = Command::new("git")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args([
                "-c",
                "user.name=Teste",
                "-c",
                "user.email=teste@example.com",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            o.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8_lossy(&o.stdout).trim_end().to_string()
    }

    struct Cenario {
        _tmp: tempfile::TempDir,
        raiz: PathBuf,
        remoto: PathBuf,
        clone: PathBuf,
        repo: RepositorioCodigo,
        git: PathBuf,
    }

    impl Cenario {
        fn novo() -> Cenario {
            let tmp = tempfile::tempdir().unwrap();
            let raiz = dunce::canonicalize(tmp.path()).unwrap();
            let semente = raiz.join("semente");
            std::fs::create_dir_all(&semente).unwrap();
            git(&semente, &["init", "-q"]);
            std::fs::write(semente.join("Fatura.java"), "class Fatura {}\n").unwrap();
            git(&semente, &["add", "-A"]);
            git(&semente, &["commit", "-q", "-m", "base"]);
            let remoto = raiz.join("remoto.git");
            git(&raiz, &["clone", "-q", "--bare", "semente", "remoto.git"]);
            let url = format!("file://{}", remoto.display());
            git(&raiz, &["clone", "-q", &url, "clone"]);
            let clone = raiz.join("clone");
            let bin = raiz.join("bin");
            std::fs::create_dir_all(&bin).unwrap();
            let git_app = script(
                &bin,
                "git",
                "GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 exec git \"$@\"",
            );
            Cenario {
                _tmp: tmp,
                repo: RepositorioCodigo {
                    forja: ForgeKind::Github,
                    host: "github.com".into(),
                    caminho: "exemplo/faturamento".into(),
                    url_clone: url,
                    pasta: Some(clone.clone()),
                    branch: "main".into(),
                    ..Default::default()
                },
                raiz,
                remoto,
                clone,
                git: git_app,
            }
        }

        fn atualizar(&self) -> CodigoNaSessao {
            self.atualizar_com(&self.git, &AtomicBool::new(false))
        }

        fn atualizar_com(&self, git: &Path, pular: &AtomicBool) -> CodigoNaSessao {
            let token = Secret::new(TOKEN);
            atualizar_para_sessao(
                git,
                &self.repo,
                &self.clone,
                Some(&token),
                PRAZO_SESSAO,
                pular,
            )
        }

        /// `n` commits novos na `main` do remoto, por outro clone.
        fn avancar_remoto(&self, nome: &str, n: usize) -> String {
            let outro = self.raiz.join(format!("outro-{nome}"));
            git(
                &self.raiz,
                &[
                    "clone",
                    "-q",
                    &format!("file://{}", self.remoto.display()),
                    outro.to_str().unwrap(),
                ],
            );
            for i in 0..n {
                std::fs::write(outro.join(format!("{nome}-{i}.java")), "novo\n").unwrap();
                git(&outro, &["add", "-A"]);
                git(&outro, &["commit", "-q", "-m", "avança"]);
            }
            git(&outro, &["push", "-q", "origin", "main"]);
            git(&outro, &["rev-parse", "HEAD"])
        }

        fn head(&self) -> String {
            git(&self.clone, &["rev-parse", "HEAD"])
        }
    }

    fn sem_token(r: &CodigoNaSessao) {
        let json = serde_json::to_string(r).unwrap();
        assert!(!json.contains(TOKEN), "{json}");
    }

    #[test]
    fn clone_limpo_e_atrasado_avanca_por_fast_forward() {
        let c = Cenario::novo();
        let antes = c.head();
        let novo = c.avancar_remoto("a", 3);
        let r = c.atualizar();
        assert_eq!(r.situacao, SituacaoCodigo::Atualizado, "{r:?}");
        assert_eq!(r.commits_novos, 3);
        assert_eq!(r.antes.as_ref().unwrap().sha, antes);
        assert_eq!(r.depois.as_ref().unwrap().sha, novo);
        assert_eq!(c.head(), novo);
        assert!(c.clone.join("a-2.java").exists());
        assert_eq!(
            r.mensagem,
            format!(
                "Código atualizado: 3 commits novos ({} → {})",
                &antes[..7],
                &novo[..7]
            )
        );
        sem_token(&r);
        // O token não foi para o .git/config.
        let config = std::fs::read_to_string(c.clone.join(".git/config")).unwrap();
        assert!(!config.contains(TOKEN));

        // De novo: em dia.
        let r = c.atualizar();
        assert_eq!(r.situacao, SituacaoCodigo::EmDia);
        assert_eq!(r.mensagem, "Código já estava atualizado");
        assert_eq!(r.depois.as_ref().unwrap().sha, novo);
    }

    #[test]
    fn alteracoes_locais_nao_mudam_nada() {
        let c = Cenario::novo();
        let antes = c.head();
        c.avancar_remoto("a", 1);
        std::fs::write(c.clone.join("Fatura.java"), "class Fatura { int x; }\n").unwrap();
        let r = c.atualizar();
        assert_eq!(r.situacao, SituacaoCodigo::AlteracoesLocais);
        assert_eq!(r.arquivos, ["Fatura.java"]);
        assert_eq!(
            r.mensagem,
            "O código não foi atualizado: há alterações locais em 1 arquivo"
        );
        assert_eq!(c.head(), antes);
        assert_eq!(
            std::fs::read_to_string(c.clone.join("Fatura.java")).unwrap(),
            "class Fatura { int x; }\n"
        );
        // Sem rede antes: o fetch nem rodou.
        assert!(
            git(&c.clone, &["rev-parse", "origin/main"]) == antes,
            "o fetch não devia ter rodado"
        );
    }

    #[test]
    fn branch_divergente_nao_muda_nada() {
        let c = Cenario::novo();
        std::fs::write(c.clone.join("Local.java"), "local\n").unwrap();
        git(&c.clone, &["add", "-A"]);
        git(&c.clone, &["commit", "-q", "-m", "local"]);
        let local = c.head();
        c.avancar_remoto("a", 1);
        let r = c.atualizar();
        assert_eq!(r.situacao, SituacaoCodigo::Divergente, "{r:?}");
        assert_eq!(c.head(), local);
        assert_eq!(r.depois.as_ref().unwrap().sha, local);
        assert!(r.mensagem.contains("divergiu"), "{}", r.mensagem);
    }

    #[test]
    fn clone_noutra_branch_nao_muda_nada() {
        let c = Cenario::novo();
        git(&c.clone, &["checkout", "-q", "-b", "trabalho"]);
        let main = git(&c.clone, &["rev-parse", "main"]);
        c.avancar_remoto("a", 1);
        let r = c.atualizar();
        assert_eq!(r.situacao, SituacaoCodigo::OutraBranch);
        assert_eq!(
            r.mensagem,
            "O código não foi atualizado: o clone está na branch trabalho, e não na main"
        );
        // Nem a referência local da main andou.
        assert_eq!(git(&c.clone, &["rev-parse", "main"]), main);
    }

    #[test]
    fn sem_rede_segue_com_o_commit_atual() {
        let c = Cenario::novo();
        let antes = c.head();
        std::fs::rename(&c.remoto, c.raiz.join("sumiu.git")).unwrap();
        let r = c.atualizar();
        assert_eq!(r.situacao, SituacaoCodigo::Falhou, "{r:?}");
        assert_eq!(c.head(), antes);
        let data = r.depois.as_ref().unwrap().data.clone().unwrap();
        assert_eq!(
            r.mensagem,
            format!(
                "Não foi possível atualizar o código; a análise usa o commit {} de {}",
                &antes[..7],
                data_br(&data)
            )
        );
        assert!(r.detalhe.is_some());
        sem_token(&r);
    }

    #[test]
    fn prazo_estourado_segue_sem_atualizar() {
        let c = Cenario::novo();
        c.avancar_remoto("a", 1);
        let antes = c.head();
        // git que trava no fetch.
        let bin = c.raiz.join("bin-lento");
        std::fs::create_dir_all(&bin).unwrap();
        let lento = script(
            &bin,
            "git",
            "for a in \"$@\"; do [ \"$a\" = fetch ] && exec sleep 30; done\n\
             GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 exec git \"$@\"",
        );
        let token = Secret::new(TOKEN);
        let r = atualizar_para_sessao(
            &lento,
            &c.repo,
            &c.clone,
            Some(&token),
            Duration::from_millis(500),
            &AtomicBool::new(false),
        );
        assert_eq!(r.situacao, SituacaoCodigo::TempoEsgotado, "{r:?}");
        assert_eq!(c.head(), antes);
    }

    #[test]
    fn pular_e_sem_clone() {
        let c = Cenario::novo();
        let antes = c.head();
        c.avancar_remoto("a", 1);
        let r = c.atualizar_com(&c.git, &AtomicBool::new(true));
        assert_eq!(r.situacao, SituacaoCodigo::Pulado);
        assert_eq!(c.head(), antes);

        let r =
            CodigoNaSessao::sem_atualizar(&c.git, &c.repo, &c.clone, SituacaoCodigo::OutraSessao);
        assert_eq!(r.depois.as_ref().unwrap().sha, antes);
        assert!(
            r.mensagem
                .starts_with("O código não foi atualizado: outra sessão")
        );

        let r = atualizar_para_sessao(
            &c.git,
            &c.repo,
            &c.raiz.join("nao-existe"),
            None,
            PRAZO_SESSAO,
            &AtomicBool::new(false),
        );
        assert_eq!(r.situacao, SituacaoCodigo::SemClone);
    }
}
