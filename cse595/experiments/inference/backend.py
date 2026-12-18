"""Local Qwen inference. Preview, mock and check need only the standard library."""

from dataclasses import dataclass


REVISIONS = {
    "0.5B": "ea3f2471cf1b1f0db85067f1ef93848e38e88c25",
    "1.5B": "2e1fd397ee46e1388853d2af2c993145b0f1098a",
    "7B": "c03e6d358207e414f1eca0bb1891e29f1db0e242",
    "14B": "aedcc2d42b622764e023cf882b6652e646b95671",
}


@dataclass(frozen=True)
class Completion:
    raw: str
    finish: str
    input_tokens: int | None = None
    output_tokens: int | None = None


class LocalQwen:
    def __init__(self, model_id: str, revision: str, device: str):
        try:
            import torch
            import transformers
        except ImportError as exc:
            raise RuntimeError(
                "The hf backend requires the packages in experiments/requirements.txt"
            ) from exc

        if device == "auto":
            device = "mps" if torch.backends.mps.is_available() else "cpu"
        if device == "mps" and not torch.backends.mps.is_available():
            raise RuntimeError("MPS is unavailable. Use --device cpu.")

        self.device = device
        self.versions = {"torch": torch.__version__, "transformers": transformers.__version__}
        dtype = torch.float16 if device == "mps" else torch.float32
        print(f"Loading {model_id} on {device} ({dtype})", flush=True)
        self.tokenizer = transformers.AutoTokenizer.from_pretrained(
            model_id, revision=revision
        )
        self.model = transformers.AutoModelForCausalLM.from_pretrained(
            model_id, revision=revision, dtype=dtype
        ).to(device).eval()

    def generate(self, messages: list[dict[str, str]], max_new_tokens: int) -> Completion:
        import torch

        inputs = self.tokenizer.apply_chat_template(
            messages,
            tokenize=True,
            add_generation_prompt=True,
            return_dict=True,
            return_tensors="pt",
        ).to(self.device)
        prompt_length = inputs["input_ids"].shape[1]
        with torch.inference_mode():
            output = self.model.generate(
                **inputs,
                do_sample=False,
                max_new_tokens=max_new_tokens,
                temperature=None,
                top_p=None,
                top_k=None,
            )

        # Decoder-only models return the prompt followed by the completion.
        tokens = output[0, prompt_length:].tolist()
        raw = self.tokenizer.decode(
            tokens, skip_special_tokens=True, clean_up_tokenization_spaces=False
        )
        eos = self.model.generation_config.eos_token_id
        stop_ids = eos if isinstance(eos, list) else [eos]
        capped = len(tokens) == max_new_tokens and tokens[-1] not in stop_ids
        return Completion(raw, "length" if capped else "stop", prompt_length, len(tokens))
