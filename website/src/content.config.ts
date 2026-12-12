import { defineCollection, z } from "astro:content";
import { glob } from "astro/loaders";

const docs = defineCollection({
  loader: glob({ pattern: "**/*.md", base: "./src/content/docs" }),
  schema: z.object({
    title: z.string(),
    subtitle: z.string().optional(),
    description: z.string(),
    group: z.enum(["start", "live-activity", "feedback", "layout"]),
    order: z.number(),
    demo: z.string().optional(),
    defaultDevice: z.enum(["mobile", "desktop"]).optional(),
    feature: z.string().optional(),
    rustExample: z.string().optional(),
    realDeviceShowcase: z.boolean().optional(),
  }),
});

export const collections = { docs };
