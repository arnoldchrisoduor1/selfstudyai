use std::sync::Arc;

use api::config::Config;
use api::{log_dependencies, router, AppState};
use learning::FsrsScheduler;
use storage::{AiProviderRepository, NewAiProvider, Repository};
use study_core::build_clock_handle;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    let config = Config::from_env()?;
    let seed = std::env::args().any(|arg| arg == "--seed");
    let prepared_seed = if seed {
        if let Err(message) = api::seed::refuse_if_production(&config.app_env) {
            eprintln!("{message}");
            std::process::exit(1);
        }
        match api::seed::prepare_file(&api::seed::fixture_path()) {
            Ok(prepared) => Some(prepared),
            Err(message) => {
                eprintln!("{message}");
                std::process::exit(1);
            }
        }
    } else {
        None
    };
    init_tracing(&config.app_env);
    config.log_summary();

    tokio::fs::create_dir_all(&config.files_dir).await?;

    let (clock, fake_clock) = build_clock_handle(&config.app_env);
    let store = storage::connect_with_clock(&config.database_url, clock).await?;
    store.ping().await?;
    api::sweep(&store).await;
    ensure_initial_provider(&store).await?;
    enable_all_flags(&store).await?;
    if let Some(prepared) = prepared_seed {
        match api::seed::apply(&store, prepared).await {
            Ok(counts) => {
                println!(
                    "profiles={} subjects={} sources={} questions={}",
                    counts.profiles, counts.subjects, counts.sources, counts.questions
                );
            }
            Err(message) => {
                eprintln!("{message}");
                std::process::exit(1);
            }
        }
        match api::seed::ensure_tutor_topics(&store).await {
            Ok(created) => println!("tutor_topics_created={created}"),
            Err(message) => {
                eprintln!("{message}");
                std::process::exit(1);
            }
        }
    }

    let state = AppState::with_scheduler(
        store,
        config.files_dir.clone(),
        config.max_upload_bytes,
        Arc::new(FsrsScheduler),
        fake_clock,
    );
    log_dependencies(&state);

    let bind = config.bind;
    let app = router(state, &config.cors_origins);
    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!(%bind, "api listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn enable_all_flags(store: &storage::Store) -> Result<(), storage::StorageError> {
    if std::env::var("FLAGS_ENABLE_ALL").ok().as_deref() != Some("1") {
        return Ok(());
    }
    for name in api::flags::REGISTRY {
        if let Err(err) = store.set_install_flag(name, true).await {
            tracing::warn!(name, error = %err, "could not enable feature flag");
        }
    }
    tracing::info!("feature flags enabled");
    Ok(())
}

async fn ensure_initial_provider(store: &storage::Store) -> Result<(), storage::StorageError> {
    let providers = store.list_providers().await?;
    if !providers.is_empty() {
        return Ok(());
    }
    let _ = store
        .create_provider(NewAiProvider {
            name: "OpenRouter".into(),
            kind: "openai_compatible".into(),
            base_url: Some("https://openrouter.ai/api".into()),
            api_key: None,
            chat_model: "deepseek/deepseek-v4.1-flash".into(),
            embedding_model: "openai/text-embedding-3-small".into(),
            embedding_dimensions: 1536,
        })
        .await?;
    tracing::info!("seeded OpenRouter AI provider without an API key");
    Ok(())
}

fn init_tracing(app_env: &str) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    if app_env == "production" {
        tracing_subscriber::registry()
            .with(filter)
            .with(tracing_subscriber::fmt::layer().json())
            .init();
    } else {
        tracing_subscriber::registry()
            .with(filter)
            .with(tracing_subscriber::fmt::layer().pretty())
            .init();
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("shutdown signal received");
}
