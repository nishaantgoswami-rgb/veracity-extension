"""LLM-powered claim extraction tool."""
from pydantic import BaseModel, Field

from .base import BaseTool


class ExtractClaimsInput(BaseModel):
    text: str = Field(description="Text to extract claims from")
    source_url: str = Field(default="", description="Source URL for attribution")


class ExtractedClaim(BaseModel):
    text: str  # the claim statement
    attribution: str = ""  # who made the claim
    confidence: float = 0.5  # extraction confidence
    is_opinion: bool = False


class ExtractClaimsOutput(BaseModel):
    claims: list[ExtractedClaim]
    source_url: str


class ExtractClaimsTool(BaseTool):
    name = "extract_claims"
    description = (
        "Extract factual claims and assertions from text using LLM analysis. "
        "Each claim is tagged with its attribution and whether it's a factual "
        "assertion or opinion. Use on scraped article text."
    )

    async def execute(self, input: ExtractClaimsInput) -> ExtractClaimsOutput:
        # Placeholder — actual LLM call implemented when orchestrator core is built
        # This tool will use the Anthropic SDK to call the configured LLM
        return ExtractClaimsOutput(claims=[], source_url=input.source_url)

    def input_schema(self) -> dict:
        return ExtractClaimsInput.model_json_schema()
