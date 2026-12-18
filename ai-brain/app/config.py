from pydantic_settings import BaseSettings


class Settings(BaseSettings):
    phantomhid_bridge_url: str = "http://127.0.0.1:9001"
    phantomhid_default_provider: str = "gemini"
    phantomhid_default_model: str = "gemini/gemini-2.5-flash"

    model_config = {"env_file": ".env", "extra": "ignore"}


settings = Settings()
