import { expect, test, type APIRequestContext, type Page } from "@playwright/test";

const apiURL = process.env.PLAYWRIGHT_API_URL ?? "http://127.0.0.1:18080";

interface TopicRow {
  id: string;
  title: string;
  source_id: string;
}

async function topicWithChunks(request: APIRequestContext, title: string, count: number) {
  const subjects = (await (await request.get(`${apiURL}/subjects`)).json()) as { id: string; name: string }[];
  expect(subjects.length).toBeGreaterThan(0);
  for (const subject of subjects) {
    const sources = (await (
      await request.get(`${apiURL}/sources?subject_id=${subject.id}`)
    ).json()) as { id: string }[];
    for (const source of sources) {
      const topics = (await (await request.get(`${apiURL}/topics?source_id=${source.id}`)).json()) as TopicRow[];
      for (const topic of topics) {
        if (topic.title !== title) continue;
        const chunks = (await (
          await request.get(`${apiURL}/chunks?source_id=${source.id}&topic_id=${topic.id}`)
        ).json()) as unknown[];
        if (chunks.length >= count) {
          return { subjectId: subject.id, subjectName: subject.name, topicId: topic.id };
        }
      }
    }
  }
  throw new Error(`missing topic ${title} with at least ${count} chunks in the API database`);
}

async function setCheckEvery(request: APIRequestContext, every: number) {
  const current = (await (await request.get(`${apiURL}/learning-settings`)).json()) as {
    settings: { tutor: Record<string, number> };
  };
  const patch = await request.patch(`${apiURL}/learning-settings`, {
    data: { tutor: { ...current.settings.tutor, check_every_n_chunks: every } },
  });
  expect(patch.ok()).toBeTruthy();
}

async function startTopic(page: Page, subjectName: string, title: string) {
  await page.goto("/tutor/");
  await page.getByTestId("tutor-subject").filter({ hasText: subjectName }).click();
  await page.getByTestId("tutor-topic").filter({ hasText: title }).click();
  await page.getByTestId("tutor-start").click();
  await expect(page.getByTestId("tutor-session")).toBeVisible();
}

async function gotIt(page: Page, times: number) {
  for (let i = 0; i < times; i += 1) {
    if ((await page.getByTestId("tutor-check").count()) > 0) return;
    const gotItBtn = page.getByTestId("tutor-got-it");
    await expect(gotItBtn).toBeEnabled({ timeout: 15_000 });
    const chunk = page.getByTestId("tutor-chunk");
    const before = await chunk.innerText();
    const stepBefore = await page.getByTestId("tutor-session").getAttribute("data-step");
    const act = page.waitForResponse(
      (res) => res.url().includes("/tutor/sessions/") && res.url().includes("/act") && res.request().method() === "POST",
      { timeout: 15_000 },
    );
    await gotItBtn.click();
    await act;
    await expect
      .poll(async () => {
        if ((await page.getByTestId("tutor-check").count()) > 0) return "check";
        const step = await page.getByTestId("tutor-session").getAttribute("data-step");
        if (step && step !== stepBefore) {
          const enabled = await gotItBtn.isEnabled().catch(() => false);
          if (enabled) return "next";
        }
        const text = await chunk.innerText().catch(() => before);
        const enabled = await gotItBtn.isEnabled().catch(() => false);
        if (text !== before && enabled) return "next";
        return "wait";
      }, { timeout: 15_000 })
      .not.toEqual("wait");
  }
}

async function answer(page: Page, option: string) {
  await page.getByRole("radio", { name: option }).click();
  await page.getByTestId("tutor-answer").click();
}

test("tutor template flow", async ({ page, request }) => {
  test.setTimeout(120_000);
  const rivers = await topicWithChunks(request, "Tutor rivers", 8);
  const gate = await topicWithChunks(request, "Tutor gate", 2);
  await setCheckEvery(request, 2);

  await startTopic(page, gate.subjectName, "Tutor gate");
  await gotIt(page, 2);
  await expect(page.getByTestId("tutor-check")).toBeVisible();
  await page.getByTestId("tutor-skip-check").click();
  await page.getByTestId("tutor-confirm-yes").click();
  await expect(page.getByTestId("tutor-gate-fail")).toBeVisible();
  await page.getByTestId("tutor-restart").click();
  await expect(page.getByTestId("tutor-got-it")).toBeEnabled({ timeout: 15_000 });
  await expect(page.getByTestId("tutor-gate-fail")).toHaveCount(0);
  await gotIt(page, 2);
  await answer(page, "From the notes");
  await expect(page.getByTestId("tutor-application")).toBeVisible();
  await answer(page, "From the notes");
  await expect(page.getByTestId("tutor-topic-done")).toBeVisible();

  await startTopic(page, rivers.subjectName, "Tutor rivers");
  await page.getByTestId("tutor-go-deeper").click();
  await page.getByTestId("tutor-go-deeper").click();
  await page.getByTestId("tutor-go-deeper").click();
  await expect(page.getByTestId("tutor-go-deeper")).toBeDisabled();
  await expect(page.getByTestId("tutor-deeper-cap")).toBeVisible();

  await gotIt(page, 2);
  await answer(page, "From the notes");
  await expect(page.getByTestId("tutor-feedback")).toBeVisible();

  await gotIt(page, 2);
  await answer(page, "Not in the notes");
  await expect(page.getByTestId("tutor-reteach")).toBeVisible();
  await answer(page, "From the notes");

  await gotIt(page, 2);
  await page.getByTestId("tutor-skip-check").click();
  await page.getByTestId("tutor-confirm-yes").click();
  await expect(page.getByTestId("tutor-check")).toHaveCount(0);

  await page.getByTestId("tutor-chat").fill("why this river?");
  await page.getByTestId("tutor-chat-send").click();
  await expect(page.getByTestId("tutor-messages")).toContainText("why this river?");

  const url = page.url();
  await page.reload();
  await expect(page.getByTestId("tutor-session")).toBeVisible();
  await expect(page.getByTestId("tutor-messages")).toContainText("why this river?");
  expect(page.url()).toBe(url);

  const id = new URL(page.url()).searchParams.get("id");
  expect(id).toBeTruthy();
  const blocked = await request.post(`${apiURL}/tutor/sessions/${id}/simulate-block`);
  expect(blocked.ok()).toBeTruthy();
  await page.reload();
  await expect(page.getByTestId("tutor-credit-blocked")).toBeVisible();
  await expect(page.getByTestId("tutor-got-it")).toBeDisabled();
});
