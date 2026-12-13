#include "ben_common.hpp"

AiState ai_agent__ai_new(int64_t speed_cps) {
  BEN_TRACE_FN("ai_agent__ai_new", "src/ai_agent.ben", 30);
  BEN_TRACE_LINE(31);
  return AiState{ben::String("hearth default: Qwen3 32B"), ben::String("Medium"), ben::String(""), ben::String(""), [&]() { auto _v0 = ChatMessage{ben::String("assistant"), ben::String("AI Chat ready. Ask about the open file, use @ to attach context, or run AI > Agent Demo.")}; ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }(), false, Driver{speed_cps, false, static_cast<int64_t>(0LL), ben::String("")}};
}

void ai_agent__ai_cycle_model(AiState& st) {
  BEN_TRACE_FN("ai_agent__ai_cycle_model", "src/ai_agent.ben", 51);
  BEN_TRACE_LINE(52);
  if (ben::contains_any(st.model, ben::String("Qwen3"))) {
    st.model = ben::String("ollama: llama3.2");
  } else {
    if (ben::contains_any(st.model, ben::String("llama"))) {
      st.model = ben::String("claude-cli (MCP)");
    } else {
      if (ben::contains_any(st.model, ben::String("claude"))) {
        st.model = ben::String("gemini-cli (MCP)");
      } else {
        st.model = ben::String("hearth default: Qwen3 32B");
      }
    }
  }
}

void ai_agent__ai_cycle_thinking(AiState& st) {
  BEN_TRACE_FN("ai_agent__ai_cycle_thinking", "src/ai_agent.ben", 61);
  BEN_TRACE_LINE(62);
  if ((st.thinking == ben::String("Medium"))) {
    st.thinking = ben::String("High");
  } else {
    if ((st.thinking == ben::String("High"))) {
      st.thinking = ben::String("Low");
    } else {
      st.thinking = ben::String("Medium");
    }
  }
}

ben::String ai_agent__ai_submit_prompt(AiState& st, const ben::String& prompt_override, const ben::String& file_context) {
  BEN_TRACE_FN("ai_agent__ai_submit_prompt", "src/ai_agent.ben", 69);
  BEN_TRACE_LINE(70);
  auto q = st.input_buf.trim();
  BEN_TRACE_LINE(71);
  if ((!prompt_override.empty())) {
    q = prompt_override.trim();
  }
  BEN_TRACE_LINE(73);
  if (q.empty()) {
    return ben::String("");
  }
  BEN_TRACE_LINE(75);
  st.input_buf = ben::String("");
  BEN_TRACE_LINE(76);
  st.messages.push_back(ChatMessage{ben::String("user"), q});
  BEN_TRACE_LINE(78);
  auto ai_url = env__get_env_or(ben::String("TURBINE_AI_URL"), ben::String("http://127.0.0.1:11434"));
  BEN_TRACE_LINE(79);
  auto ctx_q = q;
  BEN_TRACE_LINE(80);
  if ((!file_context.empty())) {
    ctx_q = (ben::String("Context:\n") + ben::to_str(file_context) + ben::String("\n\nQuestion: ") + ben::to_str(q));
  }
  BEN_TRACE_LINE(82);
  auto body = (ben::String("{\"model\":\"llama3.2\",\"prompt\":") + ben::to_str(json__quote(ctx_q)) + ben::String(",\"stream\":false}"));
  BEN_TRACE_LINE(83);
  auto r = ben::proc_exec(ben::String("curl"), ben::make_arr_or_tup(ben::String("-s"), ben::String("--max-time"), ben::String("2"), ben::String("-X"), ben::String("POST"), (ben::to_str(ai_url) + ben::String("/api/generate")), ben::String("-d"), ben::move(body)));
  BEN_TRACE_LINE(84);
  auto reply = ben::String("");
  BEN_TRACE_LINE(85);
  if (static_cast<bool>(r)) {
    auto raw = r.value_or(ben::String("")).trim();
    if ((!raw.empty())) {
      auto j = json__parse(raw);
      auto resp = ben::or_else(Json__as_str(Json__get(j, ben::String("response"))), ben::String(""));
      if ((!resp.empty())) {
        reply = ben::move(resp);
      }
    }
  }
  BEN_TRACE_LINE(92);
  if (reply.empty()) {
    reply = (ben::String("[") + ben::to_str(st.model) + ben::String(" | Think: ") + ben::to_str(st.thinking) + ben::String("] Analyzed prompt '") + ben::to_str(q) + ben::String("'. Connect Ollama at ") + ben::to_str(ai_url) + ben::String(" or set TURBINE_AI_URL for live streaming."));
  }
  BEN_TRACE_LINE(94);
  st.messages.push_back(ChatMessage{ben::String("assistant"), reply});
  BEN_TRACE_LINE(95);
  st.driver.last_reply = reply;
  BEN_TRACE_LINE(96);
  return reply;
}

