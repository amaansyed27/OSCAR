# Research behind LRA

OSCAR's memory borrows ideas, not code, from the work below. Each entry says what the authors found, what OSCAR does with it, and where the match is loose. None of these papers evaluated OSCAR, and OSCAR's own numbers are in [LRA.md](LRA.md).

## Short contexts and compaction

**You don't need long context.** Peter Belcak, Saurav Muralidharan, Jindong Jiang, Yonggan Fu, Wonmin Byeon, Hanrong Ye, Ryan Angilly, Ali Taghibakhshi, Shih-Yang Liu, Siru Ouyang, Greg Heinrich, Pavlo Molchanov (NVIDIA). [arXiv:2611.05306](https://arxiv.org/abs/2611.05306), 2026.

- Frequent compaction kept frontier models close to their full-history accuracy at 16K–48K tokens. Their best compactions were briefs for the work ahead, not summaries of what happened: the task close to verbatim, current intentions and next steps, and the artifacts the work needs. Compaction loses information, so the full record should stay readable on demand.
- OSCAR compacts against the owner's context size instead of the model's window, never rewrites the archive, and lets the model read the full record through a `recall` tool. A running brief of current work was built and measured; it did not help OSCAR's numbers and was removed.
- Loose match: they tested agentic and long-document tasks on frontier models. OSCAR applies the idea to personal conversation, with small free models writing the summaries.

## Indexing and retrieval

**LongMemEval: Benchmarking Chat Assistants on Long-Term Interactive Memory.** Di Wu and others. [arXiv:2410.10813](https://arxiv.org/abs/2410.10813), ICLR 2025.

- Retrieving by round, and indexing each round by facts extracted from it, improved recall and answers. Structured evidence and note-taking before answering also helped.
- OSCAR indexes memories by model-written synonyms, returns a history hit with its neighbouring turns, supplies evidence as structured data and asks the model to decide which evidence bears on the question. Indexing every turn by extra terms was built and measured; it did not help and was removed.

**A Simple Yet Strong Baseline for Long-Term Conversational Memory of LLM Agents.** Sizhe Zhou, Jiawei Han. [arXiv:2511.17208](https://arxiv.org/abs/2511.17208), 2025.

**SimpleMem: Efficient Lifelong Memory for LLM Agents.** Jiaqi Liu and others. [arXiv:2601.02553](https://arxiv.org/abs/2601.02553), 2026.

- Both store self-contained statements with names and times resolved, and both retrieve with dense embeddings (SimpleMem adds lexical and metadata search).
- OSCAR stores a self-contained statement beside the owner's exact quote. The quote stays the evidence, and a statement with a number or code the owner never said is discarded. OSCAR does not use embeddings yet: a model writes synonyms once, when learning, and lexical search uses them. Measured recall shows this falls short with hundreds of memories.

**Beyond Dialogue Time: Temporal Semantic Memory for Personalized LLM Agents.** Miao Su and others. [arXiv:2601.07468](https://arxiv.org/abs/2601.07468), 2026 (abstract read).

- Separates when something was said from when it happens. OSCAR stores both dates.

**LycheeMemory V2: Efficient Long-Term Memory for LLM Agents via Semantic Segment-Level Consolidation.** Dongfang Li and others. [arXiv:2608.12990](https://arxiv.org/abs/2608.12990), 2026 (abstract read).

- Batching exchanges before encoding cut construction cost sharply. OSCAR learns from up to six turns per request. It batches by size, without their segment-boundary detection.

## Forgetting

**Agentic Unlearning: When LLM Agent Meets Machine Unlearning.** Bin Wang and others. [arXiv:2602.17692](https://arxiv.org/abs/2602.17692), 2026.

**Deployment-Time Memorization in Foundation-Model Agents.** Lei (Rachel) Chen and others. [arXiv:2606.10062](https://arxiv.org/abs/2606.10062), 2026 (abstract read).

**AfterDeleteBench: Auditing Post-Deletion Information Persistence in LLM Agents.** Ehsan Saleh and others. [arXiv:2610.31366](https://arxiv.org/abs/2610.31366), 2026 (abstract read).

- Deleting only the record leaves copies in summaries, indexes and later replies, and those copies can be learned back. Purging every derived tier by provenance removes what can be recovered.
- OSCAR links each memory to the exact spans that state it, rebuilds summaries, removes tasks that repeat the fact, and asks a model once more which reply sentences paraphrase it. A test asserts that no derived table still holds a forgotten value. Hidden words are never sent for learning again.
- Loose match: OSCAR's forgetting is a recall policy. The owner's archive keeps the original until the owner deletes history, and a fact that can be reconstructed from several unrelated statements is not detected.
