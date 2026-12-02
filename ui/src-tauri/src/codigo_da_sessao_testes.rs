use std::path::Path;
use std::process::Command;

use cba_repos::{ForgeKind, RepositorioCodigo};

use super::*;
use crate::analise;
use crate::teste_base::{PROJETO, cenario};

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

/// O código do cenário vira um clone de um remoto bare, cadastrado no projeto.
struct ComRemoto {
    c: crate::teste_base::Cenario,
    remoto: std::path::PathBuf,
}

impl ComRemoto {
    fn novo() -> ComRemoto {
        let c = cenario();
        let raiz = c.dir.path();
        git(&c.codigo, &["init", "-q"]);
        git(&c.codigo, &["add", "-A"]);
        git(&c.codigo, &["commit", "-q", "-m", "base"]);
        let remoto = raiz.join("remoto.git");
        git(
            raiz,
            &[
                "clone",
                "-q",
                "--bare",
                c.codigo.to_str().unwrap(),
                remoto.to_str().unwrap(),
            ],
        );
        let url = format!("file://{}", remoto.display());
        git(&c.codigo, &["remote", "add", "origin", &url]);
        git(&c.codigo, &["fetch", "-q", "origin"]);
        git(
            &c.codigo,
            &["branch", "-q", "--set-upstream-to=origin/main", "main"],
        );
        let cadastro = Cadastro::em(c.dados.projetos());
        let mut p = cadastro.obter(PROJETO).unwrap().unwrap();
        p.repositorios.codigo = vec![RepositorioCodigo {
            forja: ForgeKind::Github,
            host: "github.com".into(),
            caminho: "exemplo/faturamento".into(),
            url_clone: url,
            pasta: Some(c.codigo.clone()),
            branch: "main".into(),
            ..Default::default()
        }];
        cadastro.salvar(&p).unwrap();
        ComRemoto { c, remoto }
    }

    fn avancar_remoto(&self) -> String {
        let outro = self.c.dir.path().join("outro");
        git(
            self.c.dir.path(),
            &[
                "clone",
                "-q",
                &format!("file://{}", self.remoto.display()),
                outro.to_str().unwrap(),
            ],
        );
        std::fs::write(outro.join("NOVO.md"), "novo\n").unwrap();
        git(&outro, &["add", "-A"]);
        git(&outro, &["commit", "-q", "-m", "novo"]);
        git(&outro, &["push", "-q", "origin", "main"]);
        git(&outro, &["rev-parse", "HEAD"])
    }

    fn head(&self) -> String {
        git(&self.c.codigo, &["rev-parse", "HEAD"])
    }

    fn criar_analise(&self) -> String {
        analise::criar_analise(&self.c.dados, PROJETO, "Como é calculada a multa?", None)
            .unwrap()
            .analise
            .id
            .to_string()
    }

    fn atualizar(&self, analise: Option<&str>) -> ResultadoAtualizacao {
        let f = Ferramentas {
            git: "git".into(),
            ..Default::default()
        };
        atualizar_codigo(
            &self.c.dados,
            PROJETO,
            analise,
            &f,
            PRAZO_SESSAO,
            &AtomicBool::new(false),
        )
        .unwrap()
    }

    fn sessao_viva(&self, projeto: &str, atualizada_ms: u64) {
        Sessoes::do_diretorio(&self.c.dados)
            .alterar("sessao-1", |_| {
                let mut r = RegistroSessao::novo("sessao-1", projeto, atualizada_ms);
                r.estado = EstadoSessao::AguardandoAnalista;
                Some(r)
            })
            .unwrap();
    }
}

#[test]
fn analise_nova_avanca_o_clone_e_registra_o_commit() {
    let s = ComRemoto::novo();
    let antes = s.head();
    let novo = s.avancar_remoto();
    let id = s.criar_analise();
    let r = s.atualizar(Some(&id));
    assert!(!r.desligado);
    assert!(r.mudou && r.indice_em_segundo_plano);
    assert_eq!(r.repositorios.len(), 1);
    assert_eq!(r.repositorios[0].situacao, SituacaoCodigo::Atualizado);
    assert_eq!(s.head(), novo);

    let amb = analise::ambiente(&s.c.dados, PROJETO).unwrap();
    let a = amb.analises.carregar(&Id::analisar(&id).unwrap()).unwrap();
    let reg = a.codigo_da_sessao.expect("registrado na análise");
    assert_eq!(reg.repositorios[0].commit.as_deref(), Some(novo.as_str()));
    assert_eq!(
        reg.repositorios[0].anterior.as_deref(),
        Some(antes.as_str())
    );
    assert!(reg.repositorios[0].atualizado);
    assert_eq!(reg.repositorios[0].situacao, "atualizado");
}

#[test]
fn outra_sessao_viva_no_projeto_impede_a_atualizacao() {
    let s = ComRemoto::novo();
    let antes = s.head();
    s.avancar_remoto();
    s.sessao_viva(PROJETO, agora_ms());
    let r = s.atualizar(None);
    assert!(!r.mudou);
    assert_eq!(r.repositorios[0].situacao, SituacaoCodigo::OutraSessao);
    assert_eq!(r.repositorios[0].depois.as_ref().unwrap().sha, antes);
    assert_eq!(s.head(), antes);
}

#[test]
fn sessao_esquecida_ha_mais_de_um_dia_nao_segura() {
    let s = ComRemoto::novo();
    let novo = s.avancar_remoto();
    let velha = agora_ms() - VALIDADE_DA_SESSAO.as_millis() as u64 - 1000;
    s.sessao_viva(PROJETO, velha);
    let r = s.atualizar(None);
    assert_eq!(r.repositorios[0].situacao, SituacaoCodigo::Atualizado);
    assert_eq!(s.head(), novo);
}

#[test]
fn preferencia_desligada_nao_mexe_em_nada() {
    let s = ComRemoto::novo();
    let antes = s.head();
    s.avancar_remoto();
    crate::configuracoes::salvar_atualizar_codigo(&s.c.dados, PROJETO, false).unwrap();
    let r = s.atualizar(None);
    assert!(r.desligado);
    assert!(r.repositorios.is_empty());
    assert_eq!(s.head(), antes);
}

#[test]
fn sessao_de_outro_projeto_so_conta_se_as_pastas_se_cruzam() {
    let s = ComRemoto::novo();
    let p = Cadastro::em(s.c.dados.projetos())
        .obter(PROJETO)
        .unwrap()
        .unwrap();
    let mut registro = RegistroSessao::novo("x", "outro", 1_000);
    registro.estado = EstadoSessao::Ativa;
    let registros = vec![registro];

    let mut separado = p.clone();
    separado.id = "outro".into();
    separado.repositorios.codigo.clear();
    separado.pastas = vec![cba_index::Pasta {
        caminho: s.c.dir.path().join("base"),
        prefixo: None,
    }];
    assert!(!outra_sessao_ativa(&p, &registros, 2_000, |_| Some(
        separado.clone()
    )));

    let mut mesmo_codigo = p.clone();
    mesmo_codigo.id = "outro".into();
    assert!(outra_sessao_ativa(&p, &registros, 2_000, |_| Some(
        mesmo_codigo.clone()
    )));

    // Encerrada ou concluída não segura.
    let mut encerrada = registros[0].clone();
    encerrada.estado = EstadoSessao::Encerrada;
    assert!(!outra_sessao_ativa(&p, &[encerrada], 2_000, |_| Some(
        mesmo_codigo.clone()
    )));
}
