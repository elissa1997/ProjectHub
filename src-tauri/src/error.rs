use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("工作区尚未初始化，请先在全局设置中选择工作目录")]
    WorkspaceNotInitialized,

    #[error("数据库错误: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("文件 IO 错误: {0}")]
    Io(#[from] std::io::Error),

    #[error("序列化错误: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("目录监听错误: {0}")]
    Notify(#[from] notify::Error),

    #[error("参数错误: {0}")]
    InvalidArgument(String),

    #[error("功能待实现: {0}")]
    NotImplemented(String),
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
