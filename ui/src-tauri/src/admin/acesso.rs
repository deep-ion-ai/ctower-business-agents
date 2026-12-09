//! Grupo `acesso` do `cba admin` (#497): os hosts do GitHub e do GitLab, os
//! tokens (PAT) no chaveiro do sistema, o comando que imprime o token e o
//! teste de cada um. É a seção "Acessos" das Configurações, sem a tela.
//!
//! A lógica é a de `acessos.rs` e `clones.rs` (a mesma que os comandos Tauri
//! chamam), e o token guardado aqui é o que o clone, o sync de issues e a
//! publicação leem do chaveiro. O valor nunca vai como argumento nem aparece na
//! saída: o JSON traz só `guardado` e a `origem` (`chaveiro`, `comando` ou
//! `nenhuma`), nunca o token nem o texto do comando.

use cba_core::dados::DiretorioDados;
use cba_repos::chaveiro::{Chaveiro, ErroToken, token_do_repositorio};
use cba_repos::demanda::Ferramentas;
use cba_repos::{ForgeKind, OrigemToken};
use serde::Serialize;

use super::registro::{Acao, Argumento, Contexto, Credencial, Entrada, Grupo, Opcao};
use super::saida::{Codigo, ErroAdmin, Resultado, Saida};
use crate::acessos::{self, FalhaTeste, HostConhecido, TesteToken, UsoHost};
use crate::clones::{self, AlvoToken};

const ARG_APAGAR: Argumento = Argumento {
    nome: "apagar",
    descricao: "a palavra apagar, para apagar o token (exige --confirmar)",
    obrigatorio: false,
};

pub const GRUPO: Grupo = Grupo {
    nome: "acesso",
    descricao: "hosts, tokens de acesso ao GitHub e ao GitLab e o teste de cada um",
    acoes: &[
        Acao {
            nome: "hosts",
            descricao: "Lista os hosts conhecidos (github.com, os dos projetos e os acrescentados \
                        à mão) com o estado do token de cada um, e os repositórios com token \
                        próprio ou comando. Nunca mostra o token.",
            retorno: "hosts [{host, forja, extra, usos [{projetoId, projetoNome, rotulo}], \
                      token {guardado, origem, teste}}] e repositorios [{projeto, repositorio, \
                      token {guardado, origem, teste}}]; origem: chaveiro, comando ou nenhuma",
            argumentos: &[],
            opcoes: &[],
            destrutiva: false,
            simulavel: false,
            credencial: Credencial::Nenhuma,
            executar: hosts,
        },
        Acao {
            nome: "host",
            descricao: "host adicionar <host> acrescenta um host à lista (sem token ainda). \
                        host remover <host> apaga o token e o comando do host e o tira da lista \
                        dos acrescentados à mão (exige --confirmar; os repositórios com token \
                        próprio não mudam).",
            retorno: "host, forja e, em remover, removido",
            argumentos: &[
                Argumento {
                    nome: "operacao",
                    descricao: "adicionar ou remover",
                    obrigatorio: true,
                },
                Argumento {
                    nome: "host",
                    descricao: "o host, sem https:// nem caminho (ex.: gitlab.empresa.com)",
                    obrigatorio: true,
                },
            ],
            opcoes: &[Opcao::valor(
                "forja",
                "github|gitlab",
                false,
                "só em adicionar: a forja do host (padrão: github para github.com, gitlab \
                 para os outros)",
            )],
            destrutiva: true,
            simulavel: false,
            credencial: Credencial::Nenhuma,
            executar: host,
        },
        Acao {
            nome: "token",
            descricao: "Guarda o token global de um host no chaveiro \
                        (--credencial-stdin ou --credencial-env NOME), usa um comando que \
                        imprime o token no lugar dele (--comando \"…\") ou apaga o token e o \
                        comando (apagar --confirmar). Uma forma por vez.",
            retorno: "host, guardado e origem (chaveiro, comando ou nenhuma)",
            argumentos: &[
                Argumento {
                    nome: "host",
                    descricao: "o host (ex.: github.com)",
                    obrigatorio: true,
                },
                ARG_APAGAR,
            ],
            opcoes: &[Opcao::valor(
                "comando",
                "CMD",
                false,
                "comando que imprime o token (ex.: \"pass show github | head -1\"); \
                 substitui o token guardado",
            )],
            destrutiva: true,
            simulavel: false,
            credencial: Credencial::Opcional,
            executar: token,
        },
        Acao {
            nome: "token-repositorio",
            descricao: "Guarda o token só de um repositório \
                        (--credencial-stdin ou --credencial-env NOME) ou o apaga \
                        (apagar --confirmar). Vale quando o cadastro do repositório usa \"token \
                        só deste repositório\".",
            retorno: "repositorio, guardado e origem (chaveiro ou nenhuma)",
            argumentos: &[
                Argumento {
                    nome: "repositorio",
                    descricao: "host/caminho (ex.: github.com/dono/repo)",
                    obrigatorio: true,
                },
                ARG_APAGAR,
            ],
            opcoes: &[],
            destrutiva: true,
            simulavel: false,
            credencial: Credencial::Opcional,
            executar: token_repositorio,
        },
        Acao {
            nome: "testar",
            descricao: "Testa o token de um host na API da forja ou o acesso de leitura a um \
                        repositório (--repositorio host/caminho). Guarda o resultado, como o \
                        Testar da tela. Token recusado e host inacessível saem com código 5 e \
                        mensagens diferentes.",
            retorno: "host ou repositorio, ok, quando (ms desde 1970), usuario e expira \
                      (AAAA-MM-DD), quando a forja informa",
            argumentos: &[Argumento {
                nome: "host",
                descricao: "o host a testar (ou use --repositorio)",
                obrigatorio: false,
            }],
            opcoes: &[Opcao::valor(
                "repositorio",
                "host/caminho",
                false,
                "testa o acesso de leitura a este repositório, com o token que ele usa",
            )],
            destrutiva: false,
            simulavel: false,
            credencial: Credencial::Nenhuma,
            executar: testar,
        },
    ],
};

fn ferramentas() -> Ferramentas {
    Ferramentas::default()
}

// ---------------------------------------------------------------------------
// Argumentos

/// O host sem esquema, porta nem caminho, em minúsculas.
fn host_de(texto: &str) -> Result<String, ErroAdmin> {
    let h = texto.trim().to_ascii_lowercase();
    if h.is_empty() || h.contains(['/', ':']) || h.contains(char::is_whitespace) {
        return Err(ErroAdmin::validacao(format!(
            "host inválido: \"{}\". Informe só o nome do host, como github.com (sem https:// \
             nem caminho)",
            texto.trim()
        )));
    }
    Ok(h)
}

/// `host/caminho` de um repositório.
fn alvo_do_repositorio(texto: &str) -> Result<AlvoToken, ErroAdmin> {
    let invalido = || {
        ErroAdmin::validacao(format!(
            "repositório inválido: \"{}\". Use host/caminho, como github.com/dono/repo (sem \
             https://)",
            texto.trim()
        ))
    };
    let t = texto.trim();
    if t.contains("://") || t.contains(char::is_whitespace) {
        return Err(invalido());
    }
    let (host, caminho) = t.split_once('/').ok_or_else(invalido)?;
    let caminho = caminho.trim_matches('/');
    if caminho.is_empty()
        || !caminho
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
    {
        return Err(invalido());
    }
    Ok(AlvoToken {
        host: host_de(host).map_err(|_| invalido())?,
        caminho: Some(caminho.to_string()),
    })
}

fn forja_de(texto: &str) -> Result<ForgeKind, ErroAdmin> {
    texto.trim().to_ascii_lowercase().parse().map_err(|_| {
        ErroAdmin::validacao(format!(
            "forja inválida: \"{}\". Use github ou gitlab",
            texto.trim()
        ))
    })
}

fn externa(e: String) -> ErroAdmin {
    ErroAdmin::falha_externa(e)
}

// ---------------------------------------------------------------------------
// hosts

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TokenSaida {
    /// Há token no chaveiro.
    guardado: bool,
    /// `chaveiro`, `comando` ou `nenhuma`. Nunca o valor nem o texto do comando.
    origem: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    teste: Option<TesteToken>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HostSaida {
    host: String,
    forja: ForgeKind,
    extra: bool,
    usos: Vec<UsoHost>,
    token: TokenSaida,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RepositorioSaida {
    projeto: String,
    repositorio: String,
    token: TokenSaida,
}

#[derive(Debug, Serialize)]
struct HostsSaida {
    hosts: Vec<HostSaida>,
    repositorios: Vec<RepositorioSaida>,
}

fn origem(guardado: bool, comando: bool) -> &'static str {
    if guardado {
        "chaveiro"
    } else if comando {
        "comando"
    } else {
        "nenhuma"
    }
}

fn hosts(ctx: &Contexto, _: &Entrada) -> Resultado {
    let f = ferramentas();
    listar(&ctx.dados, f.chaveiro.as_ref())
}

fn listar(dados: &DiretorioDados, chaveiro: &dyn Chaveiro) -> Resultado {
    let conhecidos = acessos::hosts_conhecidos(dados).map_err(externa)?;
    let proprios = acessos::repositorios_com_token_proprio(dados).map_err(externa)?;
    let alvos: Vec<AlvoToken> = conhecidos
        .iter()
        .map(|h| AlvoToken {
            host: h.host.clone(),
            caminho: None,
        })
        .chain(proprios.iter().map(|(_, r)| AlvoToken {
            host: r.host.clone(),
            caminho: Some(r.caminho.clone()),
        }))
        .collect();
    let mut estados = acessos::estado_tokens(dados, chaveiro, &alvos)
        .map_err(externa)?
        .into_iter();
    let hosts: Vec<HostSaida> = conhecidos
        .into_iter()
        .zip(estados.by_ref())
        .map(|(h, e)| HostSaida {
            token: TokenSaida {
                guardado: e.guardado,
                origem: origem(e.guardado, e.comando.is_some()),
                teste: e.teste,
            },
            host: h.host,
            forja: h.forja,
            extra: h.extra,
            usos: h.usos,
        })
        .collect();
    let repositorios: Vec<RepositorioSaida> = proprios
        .into_iter()
        .zip(estados)
        .map(|((projeto, r), e)| RepositorioSaida {
            token: TokenSaida {
                guardado: e.guardado,
                origem: origem(e.guardado, r.token == OrigemToken::Comando),
                teste: e.teste,
            },
            repositorio: format!("{}/{}", r.host.trim(), r.caminho.trim().trim_matches('/')),
            projeto,
        })
        .collect();

    let mut texto = String::from("Hosts:\n");
    for h in &hosts {
        texto.push_str(&format!(
            "  {} ({}): {}\n",
            h.host,
            h.forja.label(),
            descrever_token(&h.token)
        ));
        if !h.usos.is_empty() {
            let usos: Vec<String> = h
                .usos
                .iter()
                .map(|u| format!("{} ({})", u.projeto_nome, u.rotulo))
                .collect();
            texto.push_str(&format!("    usado por {}\n", usos.join(", ")));
        }
    }
    if !repositorios.is_empty() {
        texto.push_str("Repositórios com token próprio ou comando:\n");
        for r in &repositorios {
            texto.push_str(&format!(
                "  {} (projeto {}): {}\n",
                r.repositorio,
                r.projeto,
                descrever_token(&r.token)
            ));
        }
    }
    Ok(Saida::nova(
        HostsSaida {
            hosts,
            repositorios,
        },
        texto,
    ))
}

fn descrever_token(t: &TokenSaida) -> String {
    let base = match t.origem {
        "chaveiro" => "token guardado",
        "comando" => "token pelo comando",
        _ => return "sem token".into(),
    };
    match &t.teste {
        None => format!("{base}, não testado"),
        Some(x) if x.ok => {
            let mut extra = Vec::new();
            if let Some(u) = &x.usuario {
                extra.push(format!("de {u}"));
            }
            if let Some(e) = &x.expira {
                extra.push(format!("vale até {e}"));
            }
            let extra = if extra.is_empty() {
                String::new()
            } else {
                format!(" ({})", extra.join(", "))
            };
            format!("{base}, acesso ok no último teste{extra}")
        }
        Some(x) => format!(
            "{base}, o último teste falhou: {}",
            x.mensagem.as_deref().unwrap_or("sem detalhe")
        ),
    }
}

// ---------------------------------------------------------------------------
// host adicionar|remover

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HostFeito {
    host: String,
    forja: ForgeKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    removido: Option<bool>,
}

fn host(ctx: &Contexto, entrada: &Entrada) -> Resultado {
    let f = ferramentas();
    host_com(&ctx.dados, f.chaveiro.as_ref(), entrada)
}

fn host_com(dados: &DiretorioDados, chaveiro: &dyn Chaveiro, entrada: &Entrada) -> Resultado {
    let operacao = entrada.argumento("operacao").unwrap_or_default();
    let host = host_de(entrada.argumento("host").unwrap_or_default())?;
    let forja_pedida = entrada.valor("forja").map(forja_de).transpose()?;
    match operacao {
        "adicionar" => {
            let forja = forja_pedida.unwrap_or_else(|| acessos::forja_do_host(&host));
            let h = acessos::adicionar_host(dados, &host, forja).map_err(externa)?;
            Ok(Saida::nova(
                HostFeito {
                    host: h.host.clone(),
                    forja: h.forja,
                    removido: None,
                },
                format!(
                    "Host {} ({}) na lista. Guarde o token com: cba admin acesso token {} \
                     --credencial-env NOME",
                    h.host,
                    h.forja.label(),
                    h.host
                ),
            ))
        }
        "remover" => {
            if forja_pedida.is_some() {
                return Err(ErroAdmin::uso(
                    "--forja só vale em adicionar. Veja: cba admin acesso host --help",
                ));
            }
            let conhecido = acessos::hosts_conhecidos(dados)
                .map_err(externa)?
                .into_iter()
                .find(|h| h.host == host);
            let alvo = AlvoToken {
                host: host.clone(),
                caminho: None,
            };
            let estado = acessos::estado_tokens(dados, chaveiro, &[alvo])
                .map_err(externa)?
                .remove(0);
            let tem_token = estado.guardado || estado.comando.is_some();
            let Some(conhecido) = conhecido else {
                return Err(ErroAdmin::nao_encontrado(format!(
                    "o host {host} não está na lista. Veja: cba admin acesso hosts"
                )));
            };
            let projetos = if conhecido.usos.is_empty() {
                String::new()
            } else {
                " Ele continua na lista porque projetos o usam.".to_string()
            };
            entrada.exigir_confirmacao(&format!(
                "Removeria o acesso do host {host}: apaga o token guardado e o comando do host \
                 e o tira dos acrescentados à mão (os repositórios com token próprio não \
                 mudam).{projetos}"
            ))?;
            acessos::remover_host(dados, chaveiro, &host).map_err(externa)?;
            Ok(Saida::nova(
                HostFeito {
                    host: host.clone(),
                    forja: conhecido.forja,
                    removido: Some(true),
                },
                format!(
                    "Acesso do host {host} removido{}.{projetos}",
                    if tem_token {
                        " (token e comando apagados)"
                    } else {
                        ""
                    }
                ),
            ))
        }
        outra => Err(ErroAdmin::uso(format!(
            "operação desconhecida: {outra}. Use adicionar ou remover. Veja: cba admin acesso \
             host --help"
        ))),
    }
}

// ---------------------------------------------------------------------------
// token e token-repositorio

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TokenFeito {
    #[serde(skip_serializing_if = "Option::is_none")]
    host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    repositorio: Option<String>,
    guardado: bool,
    origem: &'static str,
}

/// O que `token` e `token-repositorio` fazem, de acordo com os argumentos.
enum Forma {
    Guardar,
    Comando(String),
    Apagar,
}

/// Exatamente uma das formas: credencial, `--comando` ou `apagar`.
fn forma(entrada: &Entrada, aceita_comando: bool) -> Result<Forma, ErroAdmin> {
    let apagar = match entrada.argumento("apagar") {
        None => false,
        Some("apagar") => true,
        Some(outro) => {
            return Err(ErroAdmin::uso(format!(
                "argumento a mais: {outro}. Para apagar, use a palavra apagar"
            )));
        }
    };
    let comando = entrada.valor("comando");
    let credencial = entrada.pediu_credencial();
    let formas = [apagar, comando.is_some(), credencial]
        .iter()
        .filter(|x| **x)
        .count();
    if formas != 1 {
        let opcoes = if aceita_comando {
            "--credencial-stdin, --credencial-env NOME, --comando \"…\" ou apagar --confirmar"
        } else {
            "--credencial-stdin, --credencial-env NOME ou apagar --confirmar"
        };
        return Err(ErroAdmin::uso(format!(
            "informe uma, e só uma, destas formas: {opcoes}"
        )));
    }
    if apagar {
        Ok(Forma::Apagar)
    } else if let Some(c) = comando {
        Ok(Forma::Comando(c.to_string()))
    } else {
        Ok(Forma::Guardar)
    }
}

fn token(ctx: &Contexto, entrada: &Entrada) -> Resultado {
    let f = ferramentas();
    token_com(&ctx.dados, f.chaveiro.as_ref(), entrada)
}

fn token_com(dados: &DiretorioDados, chaveiro: &dyn Chaveiro, entrada: &Entrada) -> Resultado {
    let host = host_de(entrada.argumento("host").unwrap_or_default())?;
    let alvo = AlvoToken {
        host: host.clone(),
        caminho: None,
    };
    let forma = forma(entrada, true)?;
    let estado = |dados: &DiretorioDados| -> Result<TokenFeito, ErroAdmin> {
        let e = acessos::estado_tokens(dados, chaveiro, std::slice::from_ref(&alvo))
            .map_err(externa)?
            .remove(0);
        Ok(TokenFeito {
            host: Some(host.clone()),
            repositorio: None,
            guardado: e.guardado,
            origem: origem(e.guardado, e.comando.is_some()),
        })
    };
    match forma {
        Forma::Apagar => {
            entrada.exigir_confirmacao(&format!(
                "Apagaria o token guardado e o comando de {host}. Os repositórios com token \
                 próprio não mudam"
            ))?;
            acessos::apagar_token_host(dados, chaveiro, &host).map_err(externa)?;
            Ok(Saida::nova(
                estado(dados)?,
                format!("Token e comando de {host} apagados."),
            ))
        }
        Forma::Comando(comando) => {
            if comando.trim().is_empty() {
                return Err(ErroAdmin::validacao(
                    "o comando está vazio: informe o comando que imprime o token \
                     (ex.: \"pass show github | head -1\")",
                ));
            }
            acessos::definir_comando_host(dados, chaveiro, &host, &comando).map_err(externa)?;
            Ok(Saida::nova(
                estado(dados)?,
                format!(
                    "{host} passa a usar o comando para obter o token (o token guardado, se \
                     havia, foi apagado). Confira com: cba admin acesso testar {host}"
                ),
            ))
        }
        Forma::Guardar => {
            let segredo = entrada
                .credencial()?
                .ok_or_else(|| ErroAdmin::uso("falta a credencial"))?;
            clones::guardar_token(dados, chaveiro, &alvo, segredo.expose()).map_err(externa)?;
            let mut saida = Saida::nova(
                estado(dados)?,
                format!(
                    "Token de {host} guardado no chaveiro do sistema. Confira com: cba admin \
                     acesso testar {host}"
                ),
            );
            let lista = acessos::hosts_conhecidos(dados).map_err(externa)?;
            if !lista.iter().any(|h| h.host == host) {
                saida = saida.com_aviso(format!(
                    "{host} não está na lista de hosts das telas: use cba admin acesso host \
                     adicionar {host} (--forja gitlab, se for GitLab) para ele aparecer lá"
                ));
            }
            Ok(saida)
        }
    }
}

fn token_repositorio(ctx: &Contexto, entrada: &Entrada) -> Resultado {
    let f = ferramentas();
    token_repositorio_com(&ctx.dados, f.chaveiro.as_ref(), entrada)
}

fn token_repositorio_com(
    dados: &DiretorioDados,
    chaveiro: &dyn Chaveiro,
    entrada: &Entrada,
) -> Resultado {
    let alvo = alvo_do_repositorio(entrada.argumento("repositorio").unwrap_or_default())?;
    let rotulo = format!(
        "{}/{}",
        alvo.host,
        alvo.caminho.as_deref().unwrap_or_default()
    );
    let forma = forma_sem_comando(entrada)?;
    let estado = || -> Result<TokenFeito, ErroAdmin> {
        let e = acessos::estado_tokens(dados, chaveiro, std::slice::from_ref(&alvo))
            .map_err(externa)?
            .remove(0);
        Ok(TokenFeito {
            host: None,
            repositorio: Some(rotulo.clone()),
            guardado: e.guardado,
            origem: origem(e.guardado, false),
        })
    };
    match forma {
        Forma::Apagar => {
            entrada.exigir_confirmacao(&format!(
                "Apagaria o token só do repositório {rotulo} (ele passa a usar o token do host)"
            ))?;
            clones::remover_token(dados, chaveiro, &alvo).map_err(externa)?;
            Ok(Saida::nova(
                estado()?,
                format!("Token do repositório {rotulo} apagado."),
            ))
        }
        Forma::Guardar => {
            let segredo = entrada
                .credencial()?
                .ok_or_else(|| ErroAdmin::uso("falta a credencial"))?;
            clones::guardar_token(dados, chaveiro, &alvo, segredo.expose()).map_err(externa)?;
            let mut saida = Saida::nova(
                estado()?,
                format!(
                    "Token do repositório {rotulo} guardado no chaveiro do sistema. Confira \
                     com: cba admin acesso testar --repositorio {rotulo}"
                ),
            );
            match acessos::repositorio_cadastrado(dados, &alvo).map_err(externa)? {
                Some(r) if r.token != OrigemToken::Proprio => {
                    saida = saida.com_aviso(format!(
                        "o cadastro de {rotulo} não usa \"token só deste repositório\": o token \
                         guardado só vale depois de mudar isso no cadastro do repositório"
                    ));
                }
                None => {
                    saida = saida.com_aviso(format!(
                        "nenhum projeto cadastra {rotulo}: o token fica guardado e vale quando \
                         um cadastro o usar"
                    ));
                }
                _ => {}
            }
            Ok(saida)
        }
        Forma::Comando(_) => unreachable!("token-repositorio não aceita --comando"),
    }
}

/// [`forma`] sem `--comando` (que a ação nem declara).
fn forma_sem_comando(entrada: &Entrada) -> Result<Forma, ErroAdmin> {
    forma(entrada, false)
}

// ---------------------------------------------------------------------------
// testar

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TesteFeito {
    #[serde(skip_serializing_if = "Option::is_none")]
    host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    repositorio: Option<String>,
    ok: bool,
    quando: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    usuario: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expira: Option<String>,
}

fn testar(ctx: &Contexto, entrada: &Entrada) -> Resultado {
    testar_com(&ctx.dados, &ferramentas(), entrada)
}

fn testar_com(dados: &DiretorioDados, f: &Ferramentas, entrada: &Entrada) -> Resultado {
    match (entrada.argumento("host"), entrada.valor("repositorio")) {
        (Some(_), Some(_)) | (None, None) => Err(ErroAdmin::uso(
            "informe o host (cba admin acesso testar <host>) ou --repositorio host/caminho, \
             um dos dois",
        )),
        (Some(h), None) => testar_host(dados, f, &host_de(h)?),
        (None, Some(r)) => testar_repositorio(dados, f, &alvo_do_repositorio(r)?),
    }
}

fn testar_host(dados: &DiretorioDados, f: &Ferramentas, host: &str) -> Resultado {
    let alvo = AlvoToken {
        host: host.into(),
        caminho: None,
    };
    let estado = acessos::estado_tokens(dados, f.chaveiro.as_ref(), &[alvo])
        .map_err(externa)?
        .remove(0);
    if !estado.guardado && estado.comando.is_none() {
        return Err(ErroAdmin::nao_encontrado(format!(
            "nenhum token guardado para {host}. Guarde com: cba admin acesso token {host} \
             --credencial-env NOME"
        )));
    }
    let conhecido: Option<HostConhecido> = acessos::hosts_conhecidos(dados)
        .map_err(externa)?
        .into_iter()
        .find(|h| h.host == host);
    let forja = conhecido
        .as_ref()
        .map_or_else(|| acessos::forja_do_host(host), |h| h.forja);
    let exemplo = conhecido.and_then(|h| h.exemplo);
    let t = acessos::testar_host(dados, f, host, forja, exemplo.as_ref()).map_err(externa)?;
    resultado_do_teste(t, Some(host), None, forja.label())
}

fn testar_repositorio(dados: &DiretorioDados, f: &Ferramentas, alvo: &AlvoToken) -> Resultado {
    let repo =
        acessos::repositorio_para_teste(dados, f.chaveiro.as_ref(), alvo).map_err(externa)?;
    let rotulo = format!(
        "{}/{}",
        alvo.host,
        alvo.caminho.as_deref().unwrap_or_default()
    );
    match token_do_repositorio(&repo, f.chaveiro.as_ref()) {
        Ok(_) => {}
        Err(e @ ErroToken::SemTokenProprio(_)) => {
            return Err(ErroAdmin::nao_encontrado(format!(
                "{e}. Guarde com: cba admin acesso token-repositorio {rotulo} --credencial-env NOME"
            )));
        }
        Err(e) => return Err(ErroAdmin::falha_externa(e.to_string())),
    }
    let t = acessos::testar_repositorio(dados, f, &repo).map_err(externa)?;
    resultado_do_teste(t, None, Some(&rotulo), repo.forja.label())
}

/// O teste guardado vira a saída: ok, ou um erro que separa o token recusado
/// do host que não respondeu (as duas, falha externa, código 5).
fn resultado_do_teste(
    t: TesteToken,
    host: Option<&str>,
    repositorio: Option<&str>,
    forja: &str,
) -> Resultado {
    let onde = host.or(repositorio).unwrap_or_default().to_string();
    if t.ok {
        let mut texto = format!("Acesso ok em {onde}");
        if let Some(u) = &t.usuario {
            texto.push_str(&format!(" (token de {u})"));
        }
        if let Some(e) = &t.expira {
            texto.push_str(&format!(", vale até {e}"));
        }
        texto.push('.');
        return Ok(Saida::nova(
            TesteFeito {
                host: host.map(str::to_string),
                repositorio: repositorio.map(str::to_string),
                ok: true,
                quando: t.quando,
                usuario: t.usuario,
                expira: t.expira,
            },
            texto,
        ));
    }
    let mensagem = t.mensagem.unwrap_or_default();
    let detalhe = limpar_detalhe(&mensagem, forja);
    let da_api = mensagem.starts_with(&format!("{forja}: ")) || mensagem.starts_with("a API do ");
    Err(match acessos::classificar_falha(&mensagem) {
        FalhaTeste::Recusado if da_api => {
            ErroAdmin::falha_externa(format!("token recusado pela API do {forja}: {detalhe}"))
        }
        FalhaTeste::Recusado => {
            ErroAdmin::falha_externa(format!("token recusado pelo servidor de {onde}: {detalhe}"))
        }
        FalhaTeste::Inacessivel => {
            ErroAdmin::falha_externa(format!("host inacessível: {onde} não respondeu: {detalhe}"))
        }
        FalhaTeste::NaoEncontrado => ErroAdmin::novo(
            Codigo::NaoEncontrado,
            format!("{onde} não encontrado com este token: {detalhe}"),
        ),
        FalhaTeste::Outra => {
            ErroAdmin::falha_externa(format!("o teste de {onde} falhou: {detalhe}"))
        }
    })
}

/// A mensagem do teste sem os prefixos que o erro de saída já diz.
fn limpar_detalhe(mensagem: &str, forja: &str) -> String {
    let mut m = mensagem.trim();
    for prefixo in [
        format!("{forja}: "),
        "recusou o token: ".to_string(),
        format!("a API do {forja} "),
    ] {
        m = m.strip_prefix(prefixo.as_str()).unwrap_or(m);
    }
    m.trim().to_string()
}

#[cfg(all(test, unix))]
mod tests;
