async (page) => {
  const { titles, exportPath } = WIKI_EXPORT_INPUT;
  const category = "Arma Reforger";
  const pageList = page.locator('textarea[name="pages"]');

  await page.goto("https://community.bistudio.com/wiki/Special:Export");
  await pageList.waitFor({ timeout: 60_000 });

  await pageList.fill(titles.join("\n"));
  await page.locator('input[name="catname"]').fill(category);
  await page.locator('button[name="addcat"]').click();
  await page.waitForFunction(
    (count) =>
      document.querySelector('textarea[name="pages"]')?.value.split("\n").length > count,
    titles.length,
    { timeout: 60_000 },
  );
  const listed = new Set(
    (await pageList.inputValue())
      .split("\n")
      .map((title) => title.trim())
      .filter((title) => title !== ""),
  );

  await page.locator('input[name="curonly"]').check();
  await page.locator('input[name="templates"]').uncheck();
  await page.locator('input[name="wpDownload"]').check();
  const download = page.waitForEvent("download", { timeout: 300_000 });
  await page.getByRole("button", { name: "Export", exact: true }).click();
  await (await download).saveAs(exportPath);

  return `Saved ${exportPath}: asked for ${listed.size} pages, ${titles.length} from the old export and the rest from the category "${category}".`;
}
